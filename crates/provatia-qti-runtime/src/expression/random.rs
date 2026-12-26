//! The random expressions, `qti-random-integer`, `qti-random-float`, and
//! `qti-random`, which draw from the random source of a session.

use provatia_qti::expression::{RandomFloat as FloatModel, RandomInteger as IntegerModel};
use provatia_qti::{Identifier, Single, VariableValue};

use super::{Parameter, Scope, Variables, float, integer, parameter};
use crate::random::Random;
use crate::unsupported::ItemSupportError;

/// `qti-random-integer`: an integer from `min` to `max` that is `min` plus a
/// whole number of `step`s (QTI 3.0.1 information model, section 7.34).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RandomInteger {
    min: Parameter<i64>,
    max: Parameter<i64>,
    step: Parameter<i64>,
}

impl RandomInteger {
    /// The expression `model` gives, its variables resolved against `scope`;
    /// `min` is 0 and `step` 1 when absent.
    pub(super) fn of(model: &IntegerModel, scope: &impl Scope) -> Result<Self, ItemSupportError> {
        let or = |written: Option<&_>, absent| {
            written.map_or(Ok(Parameter::Number(absent)), |written| {
                Parameter::of(written, scope)
            })
        };
        Ok(Self {
            min: or(model.min.as_ref(), 0)?,
            max: Parameter::of(&model.max, scope)?,
            step: or(model.step.as_ref(), 1)?,
        })
    }

    /// The variables that its attributes name.
    pub(super) fn variables(&self) -> Vec<&Identifier> {
        let Self { min, max, step } = self;
        parameter::variables([min, max, step])
    }

    /// An integer drawn from `random`, or NULL when a parameter's variable
    /// holds no integer, `min` exceeds `max`, or `step` is not positive.
    pub(super) fn evaluate(&self, variables: &impl Variables) -> VariableValue {
        let (Some(min), Some(max), Some(step)) = (
            self.min.value(variables),
            self.max.value(variables),
            self.step.value(variables),
        ) else {
            return VariableValue::Null;
        };
        if min > max || step <= 0 {
            return VariableValue::Null;
        }
        // The steps from `min` to `max` number at most 2^64, and the integer
        // drawn lies between them.
        let steps = (i128::from(max) - i128::from(min)) / i128::from(step);
        let Ok(steps) = u64::try_from(steps) else {
            return VariableValue::Null;
        };
        let drawn =
            i128::from(min) + i128::from(variables.random().at_most(steps)) * i128::from(step);
        i64::try_from(drawn).map_or(VariableValue::Null, integer)
    }
}

/// `qti-random-float`: a float from `min` to `max` (QTI 3.0.1 information
/// model, section 7.33).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RandomFloat {
    min: Parameter<f64>,
    max: Parameter<f64>,
}

impl RandomFloat {
    /// The expression `model` gives, its variables resolved against `scope`;
    /// `min` is 0 when absent.
    pub(super) fn of(model: &FloatModel, scope: &impl Scope) -> Result<Self, ItemSupportError> {
        Ok(Self {
            min: model
                .min
                .as_ref()
                .map_or(Ok(Parameter::Number(0.0)), |min| Parameter::of(min, scope))?,
            max: Parameter::of(&model.max, scope)?,
        })
    }

    /// The variables that its attributes name.
    pub(super) fn variables(&self) -> Vec<&Identifier> {
        let Self { min, max } = self;
        parameter::variables([min, max])
    }

    /// A float drawn from `random`, or NULL when a parameter's variable holds
    /// no number, or `min` exceeds `max` or either is not finite.
    pub(super) fn evaluate(&self, variables: &impl Variables) -> VariableValue {
        let (Some(min), Some(max)) = (self.min.value(variables), self.max.value(variables)) else {
            return VariableValue::Null;
        };
        if !(min.is_finite() && max.is_finite() && min <= max) {
            return VariableValue::Null;
        }
        // Weighting the bounds, rather than adding a share of their
        // difference to `min`, keeps the sum finite when the difference
        // exceeds the largest float, as between -1e308 and 1e308; the
        // rounding of the two products may step past a bound, which the
        // clamp undoes.
        let fraction = fraction(variables.random());
        float((min * (1.0 - fraction) + max * fraction).clamp(min, max))
    }
}

/// `qti-random` of `value`: one of the values of a multiple or ordered
/// container drawn from `random`, or NULL for NULL or a value of another
/// cardinality, since the operator "takes a sub-expression with a multiple or
/// ordered container value" (QTI 3.0.1 information model, section
/// 2.11.3.36). A drawn empty string is NULL.
pub(super) fn one_of(value: &VariableValue, random: &Random) -> VariableValue {
    let (VariableValue::Multiple(values) | VariableValue::Ordered(values)) = value else {
        return VariableValue::Null;
    };
    let drawn = values.len().checked_sub(1).and_then(|last| {
        let last = u64::try_from(last).ok()?;
        values.get(usize::try_from(random.at_most(last)).ok()?)
    });
    drawn.map_or(VariableValue::Null, |single: &Single| {
        VariableValue::Single(single.clone()).normalized()
    })
}

/// A float drawn uniformly from 0 up to 1, 1 excluded, from the 53 bits a
/// float holds exactly.
fn fraction(random: &Random) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a 53-bit integer is exact in a float"
    )]
    let bits = (random.next_u64() >> 11) as f64;
    bits / 2f64.powi(53)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expression::{Pattern, Work};

    /// No variable, and a random source seeded with 7.
    struct Seeded(Random, Work);

    impl Variables for Seeded {
        fn value(&self, _: &Identifier) -> VariableValue {
            VariableValue::Null
        }

        fn correct(&self, _: &Identifier) -> VariableValue {
            VariableValue::Null
        }

        fn default(&self, _: &Identifier) -> VariableValue {
            VariableValue::Null
        }

        fn random(&self) -> &Random {
            &self.0
        }

        fn pattern(&self, _: &Identifier) -> Option<&Pattern> {
            None
        }

        fn work(&self) -> &Work {
            &self.1
        }
    }

    impl Seeded {
        /// The variables, with a random source seeded with `seed`.
        fn new(seed: u64) -> Self {
            Self(Random::new(seed), Work::new())
        }
    }

    fn integers(min: i64, max: i64, step: i64) -> RandomInteger {
        RandomInteger {
            min: Parameter::Number(min),
            max: Parameter::Number(max),
            step: Parameter::Number(step),
        }
    }

    #[test]
    fn a_random_integer_is_min_plus_whole_steps_up_to_max() {
        let seeded = Seeded::new(7);
        let drawn: Vec<VariableValue> = (0..200)
            .map(|_| integers(2, 11, 3).evaluate(&seeded))
            .collect();
        for value in [2, 5, 8, 11] {
            assert!(drawn.contains(&integer(value)), "{value} is drawn");
        }
        assert!(
            drawn
                .iter()
                .all(|value| [2, 5, 8, 11].map(integer).contains(value))
        );
        assert_eq!(integers(5, 4, 1).evaluate(&seeded), VariableValue::Null);
        assert_eq!(integers(1, 4, 0).evaluate(&seeded), VariableValue::Null);
        assert!(!integers(i64::MIN, i64::MAX, 1).evaluate(&seeded).is_null());
    }

    #[test]
    fn a_random_float_lies_between_its_bounds() {
        let seeded = Seeded::new(7);
        let between = RandomFloat {
            min: Parameter::Number(-1.5),
            max: Parameter::Number(2.0),
        };
        for _ in 0..200 {
            let VariableValue::Single(Single::Float(value)) = between.evaluate(&seeded) else {
                panic!("a float is drawn")
            };
            assert!((-1.5..=2.0).contains(&value), "{value}");
        }
        let widest = RandomFloat {
            min: Parameter::Number(-1e308),
            max: Parameter::Number(1e308),
        };
        let single = RandomFloat {
            min: Parameter::Number(0.1),
            max: Parameter::Number(0.1),
        };
        for _ in 0..200 {
            let VariableValue::Single(Single::Float(value)) = widest.evaluate(&seeded) else {
                panic!("a float is drawn between the widest bounds")
            };
            assert!((-1e308..=1e308).contains(&value), "{value}");
            assert_eq!(single.evaluate(&seeded), float(0.1));
        }
        // The first draw of the source seeded with 0 is 0xe220a8397b1dcdaf,
        // whose first 53 bits are 0.8833108082136426 of 2^53.
        let balanced = RandomFloat {
            min: Parameter::Number(-2.0),
            max: Parameter::Number(2.0),
        };
        assert_eq!(
            balanced.evaluate(&Seeded::new(0)),
            float(1.533_243_232_854_570_4)
        );
        let endless = RandomFloat {
            min: Parameter::Number(0.0),
            max: Parameter::Number(f64::INFINITY),
        };
        assert_eq!(endless.evaluate(&seeded), VariableValue::Null);
        let reversed = RandomFloat {
            min: Parameter::Number(2.0),
            max: Parameter::Number(1.0),
        };
        assert_eq!(reversed.evaluate(&seeded), VariableValue::Null);
    }

    #[test]
    fn random_draws_one_value_of_a_container_and_is_null_for_any_other_value() {
        let random = Random::new(7);
        let planets = VariableValue::Ordered(vec![Single::Integer(1), Single::Integer(2)]);
        for _ in 0..20 {
            assert!([integer(1), integer(2)].contains(&one_of(&planets, &random)));
        }
        assert_eq!(one_of(&VariableValue::Null, &random), VariableValue::Null);
        assert_eq!(one_of(&integer(1), &random), VariableValue::Null);
        let empty = VariableValue::Multiple(vec![Single::String(String::new())]);
        assert_eq!(
            one_of(&empty, &random),
            VariableValue::Null,
            "an empty string"
        );
    }
}
