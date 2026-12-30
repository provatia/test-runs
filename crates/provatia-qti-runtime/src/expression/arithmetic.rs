//! The arithmetic operators: sums, products, and the other operations on
//! numbers, with QTI's NULL semantics.

use provatia_qti::expression::{MathFunction, Statistic};
use provatia_qti::{VariableValue, decimal};

use super::number::{self, Number};
use super::rounding::Rounding;
use super::{computed, finite, float, integer};

/// An operator over the numbers of any number of operands, each single or a
/// container, whose result is an integer when every number is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aggregate {
    /// `qti-sum`.
    Sum,
    /// `qti-product`.
    Product,
    /// `qti-min`.
    Min,
    /// `qti-max`.
    Max,
}

impl Aggregate {
    /// The operator applied to `operands` (QTI 3.0.1 information model,
    /// sections 2.11.3.13, 2.11.3.14, 2.11.3.16, and 2.11.3.40): NULL when
    /// an operand is NULL or holds a value that is not a number, or when the
    /// result is outside the runtime's integers or the floats
    /// (interpretation INT-033).
    pub(crate) fn apply(self, operands: &[VariableValue]) -> VariableValue {
        let Some(numbers) = numbers(operands) else {
            return VariableValue::Null;
        };
        if let Some(integers) = integers(&numbers) {
            let result = match self {
                Aggregate::Sum => {
                    i64::try_from(integers.iter().copied().map(i128::from).sum::<i128>()).ok()
                }
                Aggregate::Product => product(&integers),
                Aggregate::Min => integers.into_iter().min(),
                Aggregate::Max => integers.into_iter().max(),
            };
            return result.map_or(VariableValue::Null, integer);
        }
        let floats: Vec<f64> = numbers.iter().map(|number| number.as_float()).collect();
        match self {
            Aggregate::Sum => computed(decimal::sum(&floats), &floats),
            Aggregate::Product => computed(decimal::product(&floats), &floats),
            // A NaN is "not a numerical value", which makes the result NULL
            // (QTI 3.0.1 information model, sections 2.11.3.13 and
            // 2.11.3.14; interpretation INT-084), where `f64::min` and
            // `f64::max` would drop it.
            Aggregate::Min | Aggregate::Max if floats.iter().any(|number| number.is_nan()) => {
                VariableValue::Null
            }
            Aggregate::Min => {
                let least = floats.into_iter().reduce(f64::min);
                least.map_or(VariableValue::Null, float)
            }
            Aggregate::Max => {
                let greatest = floats.into_iter().reduce(f64::max);
                greatest.map_or(VariableValue::Null, float)
            }
        }
    }
}

/// An operator over the integers of any number of operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Divisors {
    /// `qti-gcd`.
    Gcd,
    /// `qti-lcm`.
    Lcm,
}

impl Divisors {
    /// The operator applied to `operands` (sections 2.11.3.11 and
    /// 2.11.3.12): NULL when an operand is NULL or holds a value that is not
    /// an integer, or when the result is outside the runtime's range
    /// (interpretation INT-033).
    pub(crate) fn apply(self, operands: &[VariableValue]) -> VariableValue {
        let Some(integers) = numbers(operands).and_then(|numbers| integers(&numbers)) else {
            return VariableValue::Null;
        };
        let mut magnitudes = integers.iter().map(|value| value.unsigned_abs());
        let result = match self {
            Divisors::Gcd => Some(magnitudes.fold(0, gcd)),
            Divisors::Lcm if integers.contains(&0) => Some(0),
            Divisors::Lcm => magnitudes.try_fold(1_u64, |a, b| (a / gcd(a, b)).checked_mul(b)),
        }
        .and_then(|result| i64::try_from(result).ok());
        result.map_or(VariableValue::Null, integer)
    }
}

/// An operator of two single numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arithmetic {
    /// `qti-subtract`.
    Subtract,
    /// `qti-divide`.
    Divide,
    /// `qti-power`.
    Power,
    /// `qti-integer-divide`.
    IntegerDivide,
    /// `qti-integer-modulus`.
    IntegerModulus,
}

impl Arithmetic {
    /// The operator applied to `first` and `second` (sections 2.11.3.19,
    /// 2.11.3.24, 2.11.3.25, 2.11.3.30, and 2.11.3.31): NULL when either is
    /// NULL or not a single number, or when the result is outside the
    /// runtime's integers or the floats (interpretation INT-033).
    pub(crate) fn apply(self, first: &VariableValue, second: &VariableValue) -> VariableValue {
        let (Some(x), Some(y)) = (Number::of(first), Number::of(second)) else {
            return VariableValue::Null;
        };
        let result = match (self, x, y) {
            (Arithmetic::Subtract, Number::Integer(x), Number::Integer(y)) => x.checked_sub(y),
            (Arithmetic::Subtract, x, y) => {
                let (x, y) = (x.as_float(), y.as_float());
                return computed(decimal::difference(x, y), &[x, y]);
            }
            (Arithmetic::Divide, x, y) => {
                return finite(decimal::quotient(x.as_float(), y.as_float()));
            }
            (Arithmetic::Power, x, y) => {
                return finite(decimal::settled(x.as_float().powf(y.as_float())));
            }
            (Arithmetic::IntegerDivide, Number::Integer(x), Number::Integer(y)) => {
                floor_division(x, y)
            }
            (Arithmetic::IntegerModulus, Number::Integer(x), Number::Integer(y)) => {
                floor_modulus(x, y)
            }
            (Arithmetic::IntegerDivide | Arithmetic::IntegerModulus, _, _) => None,
        };
        result.map_or(VariableValue::Null, integer)
    }
}

/// An operator of one single number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Conversion {
    /// `qti-integer-to-float`.
    IntegerToFloat,
    /// `qti-round`.
    Round,
    /// `qti-truncate`.
    Truncate,
}

impl Conversion {
    /// The operator applied to `operand` (sections 2.11.3.33, 2.11.3.37,
    /// and 2.11.3.38): NULL when it is NULL or not a single number of the
    /// kind the operator takes, and a rounded or truncated value that is not
    /// finite or not an integer of the runtime's range is NULL
    /// (interpretation INT-033).
    pub(crate) fn apply(self, operand: &VariableValue) -> VariableValue {
        let Some(number) = Number::of(operand) else {
            return VariableValue::Null;
        };
        let result = match (self, number) {
            (Conversion::IntegerToFloat, Number::Integer(value)) => {
                return float(Number::Integer(value).as_float());
            }
            (Conversion::IntegerToFloat, Number::Float(_)) => None,
            (Conversion::Round | Conversion::Truncate, Number::Integer(value)) => Some(value),
            (Conversion::Round, Number::Float(value)) => number::whole(round_half_up(value)),
            (Conversion::Truncate, Number::Float(value)) => number::whole(value.trunc()),
        };
        result.map_or(VariableValue::Null, integer)
    }
}

/// `qti-math-operator` (section 2.11.3.39): the function of `operands`, each
/// a single number, or NULL when an operand is not one or lies outside the
/// function's domain, or when the value of a finite operand is not finite
/// (interpretation INT-033).
pub(crate) fn math(function: MathFunction, operands: &[VariableValue]) -> VariableValue {
    let numbers: Option<Vec<f64>> = operands
        .iter()
        .map(|operand| Number::of(operand).map(Number::as_float))
        .collect();
    let Some(numbers) = numbers else {
        return VariableValue::Null;
    };
    let one = |apply: fn(f64) -> f64| {
        let apply = |x: f64| decimal::settled(apply(x));
        match numbers.as_slice() {
            [x] => computed(apply(*x), &numbers),
            _ => VariableValue::Null,
        }
    };
    // An integer operand is its own floor, ceiling, and sign's magnitude,
    // so it does not pass through a float.
    let rounded = |apply: fn(f64) -> f64, exact: fn(i64) -> i64| {
        let result = match operands {
            [operand] => Number::of(operand).and_then(|number| match number {
                Number::Integer(value) => Some(exact(value)),
                Number::Float(value) => number::whole(apply(value)),
            }),
            _ => None,
        };
        result.map_or(VariableValue::Null, integer)
    };
    match function {
        MathFunction::Sin => one(f64::sin),
        MathFunction::Cos => one(f64::cos),
        MathFunction::Tan => one(f64::tan),
        MathFunction::Sec => one(|x| 1.0 / x.cos()),
        MathFunction::Csc => one(|x| 1.0 / x.sin()),
        MathFunction::Cot => one(|x| 1.0 / x.tan()),
        MathFunction::Asin => one(f64::asin),
        MathFunction::Acos => one(f64::acos),
        MathFunction::Atan => one(f64::atan),
        MathFunction::Atan2 => match numbers.as_slice() {
            [y, x] => finite(decimal::settled(y.atan2(*x))),
            _ => VariableValue::Null,
        },
        MathFunction::Asec => one(|x| (1.0 / x).acos()),
        MathFunction::Acsc => one(|x| (1.0 / x).asin()),
        MathFunction::Acot => one(|x| (1.0 / x).atan()),
        MathFunction::Sinh => one(f64::sinh),
        MathFunction::Cosh => one(f64::cosh),
        MathFunction::Tanh => one(f64::tanh),
        MathFunction::Sech => one(|x| 1.0 / x.cosh()),
        MathFunction::Csch => one(|x| 1.0 / x.sinh()),
        MathFunction::Coth => one(|x| 1.0 / x.tanh()),
        MathFunction::Log => one(f64::log10),
        MathFunction::Ln => one(f64::ln),
        MathFunction::Exp => one(f64::exp),
        MathFunction::Abs => match numbers.as_slice() {
            [x] if !x.is_nan() => float(x.abs()),
            _ => VariableValue::Null,
        },
        MathFunction::Signum => rounded(|x| if x == 0.0 { 0.0 } else { x.signum() }, i64::signum),
        MathFunction::Floor => rounded(f64::floor, |x| x),
        MathFunction::Ceil => rounded(f64::ceil, |x| x),
        MathFunction::ToDegrees => one(f64::to_degrees),
        MathFunction::ToRadians => one(f64::to_radians),
    }
}

/// `qti-round-to` (section 2.11.3.43): `operand` rounded as `rounding`
/// says, an infinity to itself, or NULL when it is NULL, NaN, or not a
/// single number, or when the number of figures is not one the rounding
/// mode takes.
pub(crate) fn round_to(rounding: Option<Rounding>, operand: &VariableValue) -> VariableValue {
    let (Some(rounding), Some(number)) = (rounding, Number::of(operand)) else {
        return VariableValue::Null;
    };
    rounding
        .round(number.as_float())
        .map_or(VariableValue::Null, float)
}

/// `qti-stats-operator` (section 2.11.3.44): the statistic of the numbers
/// of `operand`, a container, or NULL when it is NULL, holds a value that
/// is not a number, or holds too few values for the statistic.
pub(crate) fn statistic(statistic: Statistic, operand: &VariableValue) -> VariableValue {
    let (VariableValue::Multiple(values) | VariableValue::Ordered(values)) = operand else {
        return VariableValue::Null;
    };
    let numbers: Option<Vec<f64>> = values
        .iter()
        .map(|value| Number::of_single(value).map(Number::as_float))
        .collect();
    let Some(numbers) = numbers else {
        return VariableValue::Null;
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "the count of a container's values is far below 2^52"
    )]
    let count = numbers.len() as f64;
    // Every statistic but the mean takes "containerSize greater than 1"
    // (section 8.36).
    if numbers.len() < 2 && statistic != Statistic::Mean {
        return VariableValue::Null;
    }
    let mean = decimal::quotient(decimal::sum(&numbers), count);
    let squares: Vec<f64> = numbers
        .iter()
        .map(|x| decimal::difference(*x, mean))
        .map(|deviation| decimal::product(&[deviation, deviation]))
        .collect();
    let variance = |count| decimal::quotient(decimal::sum(&squares), count);
    match statistic {
        Statistic::Mean => finite(mean),
        Statistic::PopulationVariance => finite(variance(count)),
        Statistic::PopulationStandardDeviation => finite(decimal::settled(variance(count).sqrt())),
        Statistic::SampleVariance => finite(variance(count - 1.0)),
        Statistic::SampleStandardDeviation => {
            finite(decimal::settled(variance(count - 1.0).sqrt()))
        }
    }
}

/// The numbers of `operands`, each single or a container, or `None` when an
/// operand is NULL or holds a value that is not a number.
fn numbers(operands: &[VariableValue]) -> Option<Vec<Number>> {
    let mut numbers = Vec::new();
    for operand in operands {
        match operand {
            VariableValue::Single(single) => {
                numbers.push(Number::of_single(single)?);
            }
            VariableValue::Multiple(values) | VariableValue::Ordered(values)
                if !values.is_empty() =>
            {
                for value in values {
                    numbers.push(Number::of_single(value)?);
                }
            }
            _ => return None,
        }
    }
    Some(numbers)
}

/// The integers `numbers` are, or `None` when one is a float.
fn integers(numbers: &[Number]) -> Option<Vec<i64>> {
    numbers
        .iter()
        .map(|number| match number {
            Number::Integer(value) => Some(*value),
            Number::Float(_) => None,
        })
        .collect()
}

/// The product of `integers`, or `None` when it is outside the runtime's
/// range. Without a 0, no factor brings a product nearer to 0, so one
/// beyond a 128-bit integer stays outside the range.
fn product(integers: &[i64]) -> Option<i64> {
    if integers.contains(&0) {
        return Some(0);
    }
    let product = integers.iter().try_fold(1_i128, |product, value| {
        product.checked_mul(i128::from(*value))
    })?;
    i64::try_from(product).ok()
}

/// `value` rounded to the nearest integer, n for every value in
/// [n - 0.5, n + 0.5) (section 2.11.3.37). The fraction is taken after the
/// floor, which a float holds exactly, so no addition rounds it first.
fn round_half_up(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// The quotient of `x` by `y`, rounded down, or `None` when `y` is 0 or the
/// quotient overflows.
fn floor_division(x: i64, y: i64) -> Option<i64> {
    let quotient = x.checked_div(y)?;
    if x % y != 0 && ((x < 0) != (y < 0)) {
        quotient.checked_sub(1)
    } else {
        Some(quotient)
    }
}

/// The remainder of `x` by `y` with the sign of `y`, the remainder of
/// [`floor_division`], or `None` when `y` is 0. It is 0 for a divisor of -1,
/// whose quotient may overflow where the remainder cannot.
fn floor_modulus(x: i64, y: i64) -> Option<i64> {
    if y == -1 {
        return Some(0);
    }
    let remainder = x.checked_rem(y)?;
    Some(if remainder != 0 && (remainder < 0) != (y < 0) {
        remainder + y
    } else {
        remainder
    })
}

/// The greatest common divisor of `a` and `b`.
fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use provatia_qti::expression::RoundingMode;
    use provatia_qti::{Canonical, Identifier, Single};

    use super::*;

    const NULL: VariableValue = VariableValue::Null;

    fn i(value: i64) -> VariableValue {
        VariableValue::Single(Single::Integer(value))
    }

    fn f(value: f64) -> VariableValue {
        VariableValue::Single(Single::Float(value))
    }

    fn integers(values: &[i64]) -> VariableValue {
        VariableValue::Multiple(values.iter().copied().map(Single::Integer).collect())
    }

    fn floats(values: &[f64]) -> VariableValue {
        VariableValue::Ordered(values.iter().copied().map(Single::Float).collect())
    }

    fn identifier() -> VariableValue {
        VariableValue::Single(Single::Identifier(Identifier::from_static("A")))
    }

    #[test]
    fn sum_product_min_and_max_take_singles_and_containers_and_null_makes_them_null() {
        let cases = [
            (Aggregate::Sum, vec![i(3), NULL], NULL),
            (Aggregate::Sum, vec![i(3), integers(&[1, 2])], i(6)),
            (Aggregate::Sum, vec![i(3), f(0.5)], f(3.5)),
            (Aggregate::Sum, vec![i(i64::MAX), i(1)], NULL),
            (Aggregate::Sum, vec![i(i64::MAX), i(1), i(-1)], i(i64::MAX)),
            (Aggregate::Product, vec![i(i64::MAX), i(2)], NULL),
            (
                Aggregate::Product,
                vec![i(1 << 62), i(2), i(-1)],
                i(i64::MIN),
            ),
            (
                Aggregate::Product,
                vec![i(i64::MAX), i(i64::MAX), i(i64::MAX), i(0)],
                i(0),
            ),
            (Aggregate::Sum, vec![i(3), identifier()], NULL),
            (Aggregate::Sum, vec![integers(&[])], NULL),
            (Aggregate::Product, vec![i(2), floats(&[1.5, 2.0])], f(6.0)),
            (Aggregate::Product, vec![i(2), NULL], NULL),
            (Aggregate::Min, vec![i(4), integers(&[-2, 9])], i(-2)),
            (Aggregate::Min, vec![f(4.5), i(9)], f(4.5)),
            (Aggregate::Max, vec![i(4), integers(&[-2, 9])], i(9)),
            (Aggregate::Max, vec![NULL, i(1)], NULL),
            (Aggregate::Min, vec![i(4), NULL], NULL),
            (Aggregate::Sum, vec![f(f64::MAX), f(f64::MAX)], NULL),
            (Aggregate::Product, vec![f(f64::MAX), i(2)], NULL),
            (
                Aggregate::Sum,
                vec![i(50), f(f64::INFINITY)],
                f(f64::INFINITY),
            ),
            (
                Aggregate::Sum,
                vec![f(f64::INFINITY), f(f64::NEG_INFINITY)],
                NULL,
            ),
            (
                Aggregate::Product,
                vec![i(-10), f(f64::INFINITY)],
                f(f64::NEG_INFINITY),
            ),
            (Aggregate::Product, vec![i(0), f(f64::INFINITY)], NULL),
        ];
        for (aggregate, operands, result) in cases {
            assert_eq!(
                aggregate.apply(&operands),
                result,
                "{aggregate:?} {operands:?}"
            );
        }
    }

    /// The test of interpretation INT-084 of the conformance suite.
    #[test]
    fn a_nan_operand_makes_min_and_max_null_in_any_position() {
        for aggregate in [Aggregate::Min, Aggregate::Max] {
            for operands in [
                vec![f(f64::NAN), i(1)],
                vec![i(1), floats(&[2.0, f64::NAN])],
            ] {
                assert_eq!(
                    aggregate.apply(&operands),
                    NULL,
                    "{aggregate:?} {operands:?}"
                );
            }
        }
    }

    #[test]
    fn gcd_and_lcm_take_integers_and_null_makes_them_null() {
        let cases = [
            (Divisors::Gcd, vec![i(12), integers(&[18, -30])], i(6)),
            (Divisors::Gcd, vec![i(0), i(0)], i(0)),
            (Divisors::Gcd, vec![i(0), i(7)], i(7)),
            (Divisors::Gcd, vec![i(4), f(2.0)], NULL),
            (Divisors::Gcd, vec![i(4), NULL], NULL),
            (Divisors::Lcm, vec![i(4), i(6)], i(12)),
            (Divisors::Lcm, vec![i(3), i(5)], i(15)),
            (Divisors::Lcm, vec![i(0), i(6)], i(0)),
            (
                Divisors::Lcm,
                vec![i(i64::MAX), i(i64::MAX - 1), i(0)],
                i(0),
            ),
            (Divisors::Lcm, vec![i(i64::MAX), i(i64::MAX - 1)], NULL),
            (Divisors::Gcd, vec![i(i64::MIN), i(0)], NULL),
            (Divisors::Lcm, vec![NULL, i(6)], NULL),
        ];
        for (divisors, operands, result) in cases {
            assert_eq!(
                divisors.apply(&operands),
                result,
                "{divisors:?} {operands:?}"
            );
        }
    }

    /// The test of interpretation INT-033 of the conformance suite.
    #[test]
    fn binary_arithmetic_follows_the_operand_types_and_is_null_outside_the_value_space() {
        let cases = [
            (Arithmetic::Subtract, i(7), i(10), i(-3)),
            (Arithmetic::Subtract, i(7), f(0.5), f(6.5)),
            (Arithmetic::Subtract, i(i64::MIN), i(1), NULL),
            (Arithmetic::Subtract, NULL, i(1), NULL),
            (Arithmetic::Divide, i(7), i(2), f(3.5)),
            (Arithmetic::Divide, i(7), i(0), NULL),
            (Arithmetic::Divide, i(7), NULL, NULL),
            (Arithmetic::Subtract, f(f64::MAX), f(-f64::MAX), NULL),
            (
                Arithmetic::Subtract,
                i(1),
                f(f64::INFINITY),
                f(f64::NEG_INFINITY),
            ),
            (
                Arithmetic::Subtract,
                f(f64::INFINITY),
                f(f64::INFINITY),
                NULL,
            ),
            (Arithmetic::Divide, f(f64::INFINITY), i(10), NULL),
            (Arithmetic::Power, i(2), i(10), f(1024.0)),
            (Arithmetic::Power, i(0), i(-1), NULL),
            (Arithmetic::Power, f(10.0), f(400.0), NULL),
            (Arithmetic::Power, NULL, i(2), NULL),
            (Arithmetic::IntegerDivide, i(-7), i(2), i(-4)),
            (Arithmetic::IntegerDivide, i(7), i(-2), i(-4)),
            (Arithmetic::IntegerDivide, i(-6), i(2), i(-3)),
            (Arithmetic::IntegerDivide, i(7), i(0), NULL),
            (Arithmetic::IntegerDivide, f(7.0), i(2), NULL),
            (Arithmetic::IntegerDivide, i(7), NULL, NULL),
            (Arithmetic::IntegerDivide, i(i64::MIN), i(-1), NULL),
            (Arithmetic::IntegerModulus, i(-7), i(2), i(1)),
            (Arithmetic::IntegerModulus, i(7), i(-2), i(-1)),
            (Arithmetic::IntegerModulus, i(-6), i(2), i(0)),
            (Arithmetic::IntegerModulus, i(6), i(-2), i(0)),
            (Arithmetic::IntegerModulus, i(7), NULL, NULL),
            (Arithmetic::IntegerModulus, i(7), i(0), NULL),
            (Arithmetic::IntegerModulus, i(i64::MIN), i(-1), i(0)),
        ];
        for (arithmetic, first, second, result) in cases {
            assert_eq!(
                arithmetic.apply(&first, &second),
                result,
                "{arithmetic:?} {first:?} {second:?}"
            );
        }
    }

    /// The test of interpretation INT-033 of the conformance suite.
    #[test]
    fn round_and_truncate_make_integers_and_are_null_where_no_integer_is() {
        let cases = [
            (Conversion::Round, f(6.5), i(7)),
            (Conversion::Round, f(6.49), i(6)),
            (Conversion::Round, f(-6.5), i(-6)),
            (Conversion::Round, f(-0.5), i(0)),
            (Conversion::Round, f(0.499_999_999_999_999_94), i(0)),
            (
                Conversion::Round,
                f(4_503_599_627_370_497.0),
                i(4_503_599_627_370_497),
            ),
            (
                Conversion::Round,
                i(9_007_199_254_740_993),
                i(9_007_199_254_740_993),
            ),
            (Conversion::Round, f(f64::INFINITY), NULL),
            (Conversion::Round, f(f64::NAN), NULL),
            (Conversion::Round, NULL, NULL),
            (Conversion::Truncate, f(-6.8), i(-6)),
            (Conversion::Truncate, f(1e300), NULL),
            // The first float beyond the greatest integer, and the least.
            (Conversion::Truncate, f(2.0_f64.powi(63)), NULL),
            (Conversion::Truncate, f(-(2.0_f64.powi(63))), i(i64::MIN)),
            (Conversion::Truncate, i(4), i(4)),
            (
                Conversion::Truncate,
                i(9_007_199_254_740_993),
                i(9_007_199_254_740_993),
            ),
            (Conversion::Truncate, NULL, NULL),
            (Conversion::IntegerToFloat, i(4), f(4.0)),
            (Conversion::IntegerToFloat, f(4.0), NULL),
            (Conversion::IntegerToFloat, NULL, NULL),
        ];
        for (conversion, operand, result) in cases {
            assert_eq!(
                conversion.apply(&operand),
                result,
                "{conversion:?} {operand:?}"
            );
        }
    }

    #[test]
    fn each_math_function_of_one_number_has_its_value() {
        let cases = [
            (MathFunction::Sin, 1.0, 0.841_470_984_807_896_5),
            (MathFunction::Cos, 1.0, 0.540_302_305_868_139_8),
            (MathFunction::Tan, 1.0, 1.557_407_724_654_902_3),
            (MathFunction::Sec, 1.0, 1.850_815_717_680_925_5),
            (MathFunction::Csc, 1.0, 1.188_395_105_778_121_2),
            (MathFunction::Cot, 1.0, 0.642_092_615_934_330_6),
            (MathFunction::Asin, 0.5, std::f64::consts::FRAC_PI_6),
            (MathFunction::Acos, 0.5, std::f64::consts::FRAC_PI_3),
            (MathFunction::Atan, 0.5, 0.463_647_609_000_806_1),
            (MathFunction::Asec, 2.0, std::f64::consts::FRAC_PI_3),
            (MathFunction::Acsc, 2.0, std::f64::consts::FRAC_PI_6),
            (MathFunction::Acot, 2.0, 0.463_647_609_000_806_1),
            (MathFunction::Sinh, 1.0, 1.175_201_193_643_801_4),
            (MathFunction::Cosh, 1.0, 1.543_080_634_815_243_7),
            (MathFunction::Tanh, 1.0, 0.761_594_155_955_764_9),
            (MathFunction::Sech, 1.0, 0.648_054_273_663_885_5),
            (MathFunction::Csch, 1.0, 0.850_918_128_239_321_6),
            (MathFunction::Coth, 1.0, 1.313_035_285_499_331_2),
            (MathFunction::Log, 1000.0, 3.0),
            (MathFunction::Ln, 2.0, std::f64::consts::LN_2),
            (MathFunction::Exp, 1.0, std::f64::consts::E),
            (MathFunction::Abs, -2.5, 2.5),
            (MathFunction::ToDegrees, std::f64::consts::PI, 180.0),
            (MathFunction::ToRadians, 180.0, std::f64::consts::PI),
        ];
        for (function, operand, expected) in cases {
            let VariableValue::Single(Single::Float(value)) = math(function, &[f(operand)]) else {
                panic!("{function} of {operand} is a float")
            };
            // A platform's functions may differ in the last places.
            assert!((value - expected).abs() < 1e-12, "{function}: {value}");
        }
    }

    #[test]
    fn a_math_function_is_null_outside_its_domain() {
        let cases = [
            (MathFunction::Sin, vec![f(0.0)], f(0.0)),
            (MathFunction::Ln, vec![f(0.0)], NULL),
            (MathFunction::Asin, vec![f(2.0)], NULL),
            (MathFunction::Csc, vec![f(0.0)], NULL),
            (
                MathFunction::Atan2,
                vec![f(1.0), f(0.0)],
                f(std::f64::consts::FRAC_PI_2),
            ),
            (MathFunction::Signum, vec![f(-3.5)], i(-1)),
            (MathFunction::Signum, vec![i(-9_007_199_254_740_993)], i(-1)),
            (MathFunction::Floor, vec![f(-3.5)], i(-4)),
            (
                MathFunction::Floor,
                vec![i(9_007_199_254_740_993)],
                i(9_007_199_254_740_993),
            ),
            (MathFunction::Ceil, vec![i(3)], i(3)),
            (MathFunction::Abs, vec![NULL], NULL),
            (MathFunction::Exp, vec![f(f64::NAN)], NULL),
            (MathFunction::Floor, vec![f(f64::NAN)], NULL),
            (MathFunction::Coth, vec![f(0.0)], NULL),
            (MathFunction::Sech, vec![f(f64::INFINITY)], f(0.0)),
            (MathFunction::Exp, vec![f(1_000.0)], NULL),
            (MathFunction::Sin, vec![f(f64::INFINITY)], NULL),
            (MathFunction::Signum, vec![f(f64::INFINITY)], i(1)),
            (MathFunction::Ceil, vec![f(f64::INFINITY)], NULL),
            (MathFunction::Signum, vec![f(0.0)], i(0)),
            (MathFunction::Ceil, vec![f(-3.5)], i(-3)),
        ];
        for (function, operands, result) in cases {
            assert_eq!(math(function, &operands), result, "{function} {operands:?}");
        }
    }

    /// The test of interpretation INT-033 of the conformance suite.
    #[test]
    fn a_math_function_of_an_infinity_is_the_infinity_the_vocabulary_gives() {
        let (infinity, negative) = (f64::INFINITY, f64::NEG_INFINITY);
        for (function, operand, result) in [
            (MathFunction::Abs, negative, infinity),
            (MathFunction::Cosh, negative, infinity),
            (MathFunction::Exp, infinity, infinity),
            (MathFunction::Exp, negative, 0.0),
            (MathFunction::Ln, infinity, infinity),
            (MathFunction::Log, infinity, infinity),
            (MathFunction::Sinh, negative, negative),
            (MathFunction::ToDegrees, negative, negative),
            (MathFunction::ToRadians, infinity, infinity),
        ] {
            assert_eq!(
                math(function, &[f(operand)]),
                f(result),
                "{function} {operand}"
            );
        }
    }

    #[test]
    fn statistics_take_a_container_of_numbers() {
        let values = floats(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]);
        let cases = [
            (Statistic::Mean, values.clone(), f(5.0)),
            (Statistic::PopulationVariance, values.clone(), f(4.0)),
            (
                Statistic::PopulationStandardDeviation,
                values.clone(),
                f(2.0),
            ),
            (Statistic::SampleVariance, values.clone(), f(32.0 / 7.0)),
            (
                Statistic::SampleStandardDeviation,
                integers(&[1, 3, 5, 7, 9]),
                f(10.0_f64.sqrt()),
            ),
            (Statistic::SampleVariance, integers(&[1]), NULL),
            (Statistic::SampleStandardDeviation, integers(&[1]), NULL),
            (Statistic::PopulationVariance, integers(&[1]), NULL),
            (Statistic::PopulationStandardDeviation, integers(&[1]), NULL),
            (Statistic::Mean, integers(&[1]), f(1.0)),
            (Statistic::Mean, i(4), NULL),
            (Statistic::Mean, NULL, NULL),
        ];
        for (name, operand, result) in cases {
            assert_eq!(statistic(name, &operand), result, "{name} {operand:?}");
        }
    }

    /// The test of interpretation INT-119 of the conformance suite.
    #[test]
    fn a_zero_that_an_operator_gives_has_no_sign() {
        let whole = Rounding::new(RoundingMode::DecimalPlaces, 0);
        let least = [f(1e-320), f(-1e-320)];
        for zero in [round_to(whole, &f(-0.4)), Aggregate::Product.apply(&least)] {
            let written: Vec<_> = zero.singles().map(Single::canonical).collect();
            assert_eq!(written, ["0"]);
        }
    }

    /// The test of interpretation INT-051 of the conformance suite.
    #[test]
    fn round_to_rounds_a_number_and_keeps_an_infinity() {
        let figures = Rounding::new(RoundingMode::SignificantFigures, 3);
        assert_eq!(round_to(figures, &f(3.175)), f(3.18));
        assert_eq!(
            round_to(figures, &f(f64::NEG_INFINITY)),
            f(f64::NEG_INFINITY)
        );
        assert_eq!(round_to(figures, &NULL), NULL);
        assert_eq!(round_to(None, &f(3.175)), NULL);
        let places = Rounding::new(RoundingMode::DecimalPlaces, i64::MAX);
        assert_eq!(
            round_to(places, &f(1.5)),
            f(1.5),
            "more places than a float has"
        );
    }
}
