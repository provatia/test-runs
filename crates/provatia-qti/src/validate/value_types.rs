//! The type of what an expression gives, as far as its document tells it,
//! and the types that what holds it takes.

use std::fmt;

use crate::expression::{
    BinaryOperator, ContainerOperator, Expression, MathFunction, TestVariables, UnaryOperator,
    VariadicOperator,
};
use crate::simple_types::Identifier;
use crate::variables::{BaseType, Cardinality, ValueType};

/// Whether no value of the type `given` is one of the type `declared`, as far
/// as both are known.
pub(super) fn misfit(declared: ValueType, given: ValueType) -> bool {
    differ(declared.cardinality, given.cardinality) || differ(declared.base_type, given.base_type)
}

/// Whether both are known, and are not the same.
pub(super) fn differ<T: Copy + PartialEq>(declared: Option<T>, given: Option<T>) -> bool {
    declared.is_some() && given.is_some() && declared != given
}

/// The type of every value of `expression` but NULL, as far as the
/// expression, `types`, which gives the type of a variable, and `collected`,
/// which gives the base type of the numbers a `qti-test-variables` reads of
/// the items, tell it (QTI 3.0.1 information model, section 2.11): nothing of
/// a custom operator, and not the base type of a field of a record.
pub(super) fn value_type(
    expression: &Expression,
    types: &impl Fn(&Identifier) -> Option<ValueType>,
    collected: &impl Fn(&TestVariables) -> Option<BaseType>,
) -> ValueType {
    let of = |operand: &Expression| value_type(operand, types, collected);
    let values = |cardinality, base_type| ValueType {
        cardinality: Some(cardinality),
        base_type,
    };
    let container = |cardinality, operands: &[Expression]| {
        let base_types = operands.iter().filter_map(|operand| of(operand).base_type);
        values(cardinality, shared(base_types))
    };
    let base_type = match expression {
        Expression::Variable(read) => {
            let declared = known(types(&read.identifier));
            return ValueType {
                // A weight makes a float of an item's integer, and leaves
                // that of a test's own outcome.
                base_type: declared.base_type.filter(|base_type| {
                    read.weight_identifier.is_none() || *base_type != BaseType::Integer
                }),
                ..declared
            };
        }
        Expression::Default(read) | Expression::Correct(read) => {
            return known(types(&read.identifier));
        }
        Expression::TestVariables(read) => {
            return values(Cardinality::Multiple, of_test_variables(read, collected));
        }
        Expression::OutcomeMaximum(_) | Expression::OutcomeMinimum(_) => {
            return values(Cardinality::Multiple, Some(BaseType::Float));
        }
        Expression::Container(ContainerOperator::Multiple, operands) => {
            return container(Cardinality::Multiple, operands);
        }
        Expression::Container(ContainerOperator::Ordered, operands) => {
            return container(Cardinality::Ordered, operands);
        }
        Expression::Repeat(repeat) => return container(Cardinality::Ordered, &repeat.operands),
        // The second operand is the container the values are deleted from.
        Expression::Binary(BinaryOperator::Delete, operands, _) => return of(&operands[1]),
        Expression::Null | Expression::CustomOperator(_) => return known(None),
        Expression::BaseValue(value) => Some(value.value().base_type()),
        Expression::FieldValue(_) => None,
        Expression::Index(index) => of(&index.operand).base_type,
        Expression::Unary(UnaryOperator::Random, operand) => of(operand).base_type,
        Expression::Sum(operands)
        | Expression::Variadic(
            VariadicOperator::Product | VariadicOperator::Max | VariadicOperator::Min,
            operands,
        ) => number(operands.iter().map(of)),
        Expression::Binary(BinaryOperator::Subtract, operands, _) => {
            number(operands.iter().map(of))
        }
        Expression::MapResponse(_)
        | Expression::MapResponsePoint(_)
        | Expression::MathConstant(_)
        | Expression::RandomFloat(_)
        | Expression::RoundTo(_)
        | Expression::StatsOperator(..)
        | Expression::Binary(BinaryOperator::Divide | BinaryOperator::Power, ..)
        | Expression::Unary(UnaryOperator::IntegerToFloat, _) => Some(BaseType::Float),
        Expression::MathOperator(function, _) => Some(match function {
            MathFunction::Floor | MathFunction::Ceil | MathFunction::Signum => BaseType::Integer,
            _ => BaseType::Float,
        }),
        Expression::RandomInteger(_)
        | Expression::NumberCorrect(_)
        | Expression::NumberIncorrect(_)
        | Expression::NumberPresented(_)
        | Expression::NumberResponded(_)
        | Expression::NumberSelected(_)
        | Expression::Variadic(VariadicOperator::Gcd | VariadicOperator::Lcm, _)
        | Expression::Binary(BinaryOperator::IntegerDivide | BinaryOperator::IntegerModulus, ..)
        | Expression::Unary(
            UnaryOperator::ContainerSize | UnaryOperator::Round | UnaryOperator::Truncate,
            _,
        ) => Some(BaseType::Integer),
        Expression::Variadic(VariadicOperator::And | VariadicOperator::Or, _)
        | Expression::Binary(
            BinaryOperator::Contains
            | BinaryOperator::DurationGte
            | BinaryOperator::DurationLt
            | BinaryOperator::Gt
            | BinaryOperator::Gte
            | BinaryOperator::Lt
            | BinaryOperator::Lte
            | BinaryOperator::Match
            | BinaryOperator::Member,
            ..,
        )
        | Expression::Unary(UnaryOperator::IsNull | UnaryOperator::Not, _)
        | Expression::AnyN(_)
        | Expression::Equal(_)
        | Expression::EqualRounded(_)
        | Expression::Inside(_)
        | Expression::PatternMatch(_)
        | Expression::StringMatch(_)
        | Expression::Substring(_) => Some(BaseType::Boolean),
    };
    values(Cardinality::Single, base_type)
}

/// The base type of the numbers that `read` reads of the items, which
/// `collected` gives as their items declare it.
fn of_test_variables(
    read: &TestVariables,
    collected: &impl Fn(&TestVariables) -> Option<BaseType>,
) -> Option<BaseType> {
    match read.base_type {
        // A weight makes a float of each number.
        None | Some(BaseType::Integer) if read.weight_identifier.is_some() => Some(BaseType::Float),
        None => collected(read),
        stated => stated,
    }
}

/// The values that an operator, a condition, or a lookup table takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Taken {
    cardinalities: &'static [Cardinality],
    /// Empty where it takes values of any base type.
    base_types: &'static [BaseType],
}

impl Taken {
    /// What a condition takes.
    pub(super) const BOOLEAN: Self = Self::single(&[BaseType::Boolean]);

    /// A single value of one of `base_types`.
    pub(super) const fn single(base_types: &'static [BaseType]) -> Self {
        Self {
            cardinalities: &[Cardinality::Single],
            base_types,
        }
    }

    /// What `expression` takes as each of its operands (QTI 3.0.1 information
    /// model, section 2.11.3), or `None` where it takes any, or a second one
    /// that fits the first. `None` too where it gives an operand it does not
    /// take a result: `qti-container-size` tells a single variable without a
    /// value, 0, from one with a value; and of `qti-gcd`, `qti-lcm`,
    /// `qti-max`, `qti-min`, and `qti-stats-operator` the section says that
    /// "if any of the sub-expressions is not a numerical value, then the
    /// result is NULL".
    pub(super) fn by(expression: &Expression) -> Option<Self> {
        use BaseType::{Duration, Float, Integer, Point, String};
        use Cardinality::{Multiple, Ordered, Record, Single};
        let numbers = &[Integer, Float];
        let any = &[Single, Multiple, Ordered];
        let (cardinalities, base_types): (&[Cardinality], &[BaseType]) = match expression {
            Expression::AnyN(_)
            | Expression::Variadic(VariadicOperator::And | VariadicOperator::Or, _)
            | Expression::Unary(UnaryOperator::Not, _) => return Some(Self::BOOLEAN),
            Expression::Equal(_)
            | Expression::EqualRounded(_)
            | Expression::MathOperator(..)
            | Expression::RoundTo(_)
            | Expression::Unary(UnaryOperator::Round | UnaryOperator::Truncate, _)
            | Expression::Binary(
                BinaryOperator::Divide
                | BinaryOperator::Gt
                | BinaryOperator::Gte
                | BinaryOperator::Lt
                | BinaryOperator::Lte
                | BinaryOperator::Power
                | BinaryOperator::Subtract,
                ..,
            ) => (&[Single], numbers),
            Expression::Binary(
                BinaryOperator::IntegerDivide | BinaryOperator::IntegerModulus,
                ..,
            )
            | Expression::Unary(UnaryOperator::IntegerToFloat, _) => (&[Single], &[Integer]),
            Expression::Binary(BinaryOperator::DurationGte | BinaryOperator::DurationLt, ..) => {
                (&[Single], &[Duration])
            }
            Expression::PatternMatch(_) | Expression::StringMatch(_) | Expression::Substring(_) => {
                (&[Single], &[String])
            }
            Expression::Variadic(VariadicOperator::Product, _) | Expression::Sum(_) => {
                (any, numbers)
            }
            Expression::Inside(_) => (any, &[Point]),
            Expression::Container(ContainerOperator::Multiple, _) => (&[Single, Multiple], &[]),
            Expression::Container(ContainerOperator::Ordered, _) | Expression::Repeat(_) => {
                (&[Single, Ordered], &[])
            }
            Expression::Unary(UnaryOperator::Random, _) => (&[Multiple, Ordered], &[]),
            Expression::Index(_) => (&[Ordered], &[]),
            Expression::FieldValue(_) => (&[Record], &[]),
            _ => return None,
        };
        Some(Self {
            cardinalities,
            base_types,
        })
    }

    /// Whether it takes a value of the type `given`, as far as that is known.
    pub(super) fn admits(self, given: ValueType) -> bool {
        let is_among =
            |base_type| self.base_types.is_empty() || self.base_types.contains(base_type);
        given
            .cardinality
            .is_none_or(|given| self.cardinalities.contains(&given))
            && given.base_type.as_ref().is_none_or(is_among)
    }
}

impl fmt::Display for Taken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cardinalities: Vec<_> = self.cardinalities.iter().map(|one| one.token()).collect();
        write!(f, "a value of cardinality {}", cardinalities.join(" or "))?;
        if self.base_types.is_empty() {
            return Ok(());
        }
        let base_types: Vec<_> = self.base_types.iter().map(|one| one.token()).collect();
        write!(f, " and base type {}", base_types.join(" or "))
    }
}

/// `value_type`, or the type of which nothing is known.
fn known(value_type: Option<ValueType>) -> ValueType {
    value_type.unwrap_or(ValueType {
        cardinality: None,
        base_type: None,
    })
}

/// The base type that all of `base_types` are, those of the values of a
/// container, which holds none of another.
fn shared(mut base_types: impl Iterator<Item = BaseType>) -> Option<BaseType> {
    let first = base_types.next()?;
    base_types.all(|other| other == first).then_some(first)
}

/// The base type of the sum, difference, product, minimum, or maximum of
/// `operands`: a float when one of them is, an integer when all are, and
/// unknown otherwise (QTI 3.0.1 information model, section 2.11.3).
fn number(operands: impl Iterator<Item = ValueType>) -> Option<BaseType> {
    let mut base_type = Some(BaseType::Integer);
    for operand in operands {
        match operand.base_type {
            Some(BaseType::Float) => return Some(BaseType::Float),
            Some(BaseType::Integer) => {}
            _ => base_type = None,
        }
    }
    base_type
}
