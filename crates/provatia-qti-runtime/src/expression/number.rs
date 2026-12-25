//! The numbers the arithmetic and comparison operators take: the values of
//! the numerical base types, integer and float.

use std::cmp::Ordering;

use provatia_qti::{Single, VariableValue};

/// A value of a numerical base type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Number {
    Integer(i64),
    Float(f64),
}

impl Number {
    /// The number `value` holds, or `None` when it is NULL or not a single
    /// integer or float.
    pub(crate) fn of(value: &VariableValue) -> Option<Self> {
        match value {
            VariableValue::Single(single) => Self::of_single(single),
            _ => None,
        }
    }

    /// The number `single` is, or `None` when it is of another base type.
    pub(crate) fn of_single(single: &Single) -> Option<Self> {
        match single {
            Single::Integer(value) => Some(Number::Integer(*value)),
            Single::Float(value) => Some(Number::Float(*value)),
            _ => None,
        }
    }

    /// The number as a float, the nearest one for a large integer.
    pub(crate) fn as_float(self) -> f64 {
        match self {
            #[expect(
                clippy::cast_precision_loss,
                reason = "QTI computes with an integer and a float as floats"
            )]
            Number::Integer(value) => value as f64,
            Number::Float(value) => value,
        }
    }

    /// How the number compares with `other`, exactly, with no integer
    /// rounded to a float, or `None` when either is NaN.
    pub(crate) fn compare(self, other: Number) -> Option<Ordering> {
        match (self, other) {
            (Number::Integer(x), Number::Integer(y)) => Some(x.cmp(&y)),
            (Number::Float(x), Number::Float(y)) => x.partial_cmp(&y),
            (Number::Integer(x), Number::Float(y)) => compare_integer(x, y),
            (Number::Float(x), Number::Integer(y)) => compare_integer(y, x).map(Ordering::reverse),
        }
    }
}

/// `value`, a whole number, as an integer of the runtime's range, or `None`
/// when it is not finite or out of that range.
pub(crate) fn whole(value: f64) -> Option<i64> {
    // 2^63; every whole float from -2^63 to just below 2^63 converts exactly.
    let limit = 2.0_f64.powi(63);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is whole and within the range of an i64"
    )]
    let converted = value as i64;
    (-limit..limit).contains(&value).then_some(converted)
}

/// How the integer `x` compares with the float `y`, exactly: by the floor
/// of `y`, which a float in the range of an integer holds exactly, and
/// then by its fraction.
fn compare_integer(x: i64, y: f64) -> Option<Ordering> {
    if y.is_nan() {
        return None;
    }
    let floor = y.floor();
    let Some(whole) = whole(floor) else {
        return Some(if y > 0.0 {
            Ordering::Less
        } else {
            Ordering::Greater
        });
    };
    Some(match x.cmp(&whole) {
        Ordering::Equal if y > floor => Ordering::Less,
        ordering => ordering,
    })
}
