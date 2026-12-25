//! The type of what an expression gives, as far as its document tells it.

use crate::expression::{
    BinaryOperator, ContainerOperator, Expression, MathFunction, UnaryOperator, VariadicOperator,
};
use crate::simple_types::Identifier;
use crate::variables::{BaseType, Cardinality, ValueType};

/// Whether no value of the type `given` is one of the type `declared`, as far
/// as both are known.
pub(crate) fn misfit(declared: ValueType, given: ValueType) -> bool {
    differ(declared.cardinality, given.cardinality) || differ(declared.base_type, given.base_type)
}

/// Whether both are known, and are not the same.
pub(super) fn differ<T: Copy + PartialEq>(declared: Option<T>, given: Option<T>) -> bool {
    declared.is_some() && given.is_some() && declared != given
}

/// The type of every value of `expression` but NULL, as far as the
/// expression and `types`, which gives the type of a variable, tell it (QTI
/// 3.0.1 information model, section 2.11): nothing of a custom operator, and
/// not the base type of a field of a record.
pub(crate) fn value_type(
    expression: &Expression,
    types: &impl Fn(&Identifier) -> Option<ValueType>,
) -> ValueType {
    let of = |operand: &Expression| value_type(operand, types);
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
            // A weight makes the values floats.
            let base_type = read.base_type.filter(|_| read.weight_identifier.is_none());
            return values(Cardinality::Multiple, base_type);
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
