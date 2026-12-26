//! An expression of the model in the form the runtime evaluates it.

use std::f64::consts::{E, PI};

use provatia_qti::Identifier;
use provatia_qti::expression::{
    AnyN, BinaryOperator, EqualRounded, Expression as Model, Inside, ItemSubset, MathConstant,
    RoundTo, RoundingMode, UnaryOperator, VariadicOperator,
};

use super::area::Area;
use super::arithmetic::{Aggregate, Arithmetic, Conversion, Divisors};
use super::container::{Collection, ContainerOperation};
use super::logic::{Comparison, Connective, Tolerance};
use super::mapping::{AreaMapping, Mapping};
use super::pattern::PatternSource;
use super::random::{RandomFloat, RandomInteger};
use super::text::StringComparison;
use super::{Count, Expression, ItemSubsetExpression, Parameter, Patterns, Scope};
use crate::unsupported::ItemSupportError;

impl Expression {
    /// `expression` in the form the runtime evaluates it, each variable it
    /// names resolved against `scope` and each pattern compiled into
    /// `patterns`.
    pub(crate) fn of(
        expression: &Model,
        scope: &impl Scope,
        patterns: &Patterns,
    ) -> Result<Self, ItemSupportError> {
        let all = |operands| all(operands, scope, patterns);
        let one = |operand| one(operand, scope, patterns);
        let two = |operands| two(operands, scope, patterns);
        let items = |built| of_items(expression, scope, built);
        let count =
            |count, subset: &ItemSubset| items(ItemSubsetExpression::Count(count, subset.clone()));
        Ok(match expression {
            Model::BaseValue(value) => Expression::BaseValue(value.value().clone()),
            Model::Variable(variable) => {
                let identifier = scope.variable(&variable.identifier)?.clone();
                match &variable.weight_identifier {
                    Some(weight) if scope.outcome_processing() => {
                        Expression::WeightedVariable(identifier, weight.clone())
                    }
                    // A weight applies only in outcome processing (section
                    // 7.47.2).
                    Some(_) | None => Expression::Variable(identifier),
                }
            }
            Model::Correct(variable) => {
                scope.response(&variable.identifier)?;
                Expression::Correct(variable.identifier.clone())
            }
            Model::Default(variable) => {
                Expression::Default(scope.variable(&variable.identifier)?.clone())
            }
            Model::MapResponse(variable) => map_response(&variable.identifier, scope)?,
            Model::MapResponsePoint(variable) => map_response_point(&variable.identifier, scope)?,
            Model::MathConstant(constant) => Expression::MathConstant(match constant {
                MathConstant::Pi => PI,
                MathConstant::E => E,
            }),
            Model::Null => Expression::Null,
            Model::Unary(operator, operand) => unary(*operator, one(operand)?),
            Model::Binary(operator, operands, _) => binary(*operator, two(operands)?),
            Model::Container(operator, operands) => Expression::Container(
                ContainerOperation::Collection(Collection::of(*operator), all(operands)?),
            ),
            Model::Index(index) => ContainerOperation::index(index, scope, patterns)?,
            Model::FieldValue(field) => ContainerOperation::field_value(field, scope, patterns)?,
            Model::Repeat(repeat) => ContainerOperation::repeat(repeat, scope, patterns)?,
            Model::StringMatch(string_match) => Expression::StringMatch(
                StringComparison::of(string_match),
                two(&string_match.operands)?,
            ),
            // "true if the first expression is a substring of the second"
            // (section 2.11.3.46): the second holds the first.
            Model::Substring(substring) => {
                let [part, whole] = &*substring.operands;
                let comparison = StringComparison {
                    case_sensitive: *substring.case_sensitive.value(),
                    containing: true,
                };
                let of = |operand| Expression::of(operand, scope, patterns);
                Expression::StringMatch(comparison, Box::new([of(whole)?, of(part)?]))
            }
            Model::Variadic(operator, operands) => variadic(*operator, all(operands)?),
            Model::Sum(operands) => Expression::Aggregate(Aggregate::Sum, all(operands)?),
            Model::AnyN(any_n) => any_n_of(any_n, scope, patterns)?,
            Model::Equal(equal) => {
                Expression::Equal(Tolerance::of(equal, scope)?, two(&equal.operands)?)
            }
            Model::EqualRounded(equal) => equal_rounded(equal, scope, patterns)?,
            Model::RoundTo(round_to) => self::round_to(round_to, scope, patterns)?,
            Model::MathOperator(function, operands) => Expression::Math(*function, all(operands)?),
            Model::StatsOperator(statistic, operand) => {
                Expression::Statistic(*statistic, one(operand)?)
            }
            Model::Inside(inside) => self::inside(inside, scope, patterns)?,
            Model::RandomInteger(random) => {
                Expression::RandomInteger(RandomInteger::of(random, scope)?)
            }
            Model::RandomFloat(random) => Expression::RandomFloat(RandomFloat::of(random, scope)?),
            Model::PatternMatch(pattern_match) => Expression::PatternMatch(
                PatternSource::of(pattern_match, scope, patterns)?,
                one(&pattern_match.operand)?,
            ),
            Model::NumberCorrect(subset) => count(Count::Correct, subset)?,
            Model::NumberIncorrect(subset) => count(Count::Incorrect, subset)?,
            Model::NumberPresented(subset) => count(Count::Presented, subset)?,
            Model::NumberResponded(subset) => count(Count::Responded, subset)?,
            Model::NumberSelected(subset) => count(Count::Selected, subset)?,
            Model::OutcomeMaximum(bound) | Model::OutcomeMinimum(bound) => {
                items(ItemSubsetExpression::Bound {
                    maximum: matches!(expression, Model::OutcomeMaximum(_)),
                    items: bound.items.clone(),
                    outcome: bound.outcome_identifier.clone(),
                    weight: bound.weight_identifier.clone(),
                })?
            }
            Model::TestVariables(variables) => items(ItemSubsetExpression::Values {
                items: variables.items.clone(),
                variable: variables.variable_identifier.clone(),
                weight: variables.weight_identifier.clone(),
                base_type: variables.base_type,
            })?,
            // A vendor's operator, whose behaviour QTI does not define.
            Model::CustomOperator(_) => {
                return Err(ItemSupportError::Expression(expression.name()));
            }
        })
    }
}

/// `built`, an expression of outcome processing over a subset of a test's
/// items, which `expression` writes, when `scope` is that of outcome
/// processing.
fn of_items(
    expression: &Model,
    scope: &impl Scope,
    built: ItemSubsetExpression,
) -> Result<Expression, ItemSupportError> {
    if scope.outcome_processing() {
        Ok(Expression::Items(built))
    } else {
        Err(ItemSupportError::Expression(expression.name()))
    }
}

/// `qti-map-response` of the response variable `identifier` names in
/// `scope`, which outcome processing names with the item it belongs to.
fn map_response(
    identifier: &Identifier,
    scope: &impl Scope,
) -> Result<Expression, ItemSupportError> {
    let declaration = scope.response(identifier)?;
    let mapping = scope.tables().mappings.of(declaration, Mapping::of)?;
    Ok(Expression::MapResponse(identifier.clone(), mapping))
}

/// `qti-map-response-point` of the response variable `identifier` names in
/// `scope`, its areas in the coordinate space `scope` gives the variable.
fn map_response_point(
    identifier: &Identifier,
    scope: &impl Scope,
) -> Result<Expression, ItemSupportError> {
    let (declaration, space) = (scope.response(identifier)?, scope.space(identifier));
    let areas = &scope.tables().area_mappings;
    let mapping = areas.of(declaration, |declaration| {
        AreaMapping::of(declaration, space)
    })?;
    Ok(Expression::MapResponsePoint(identifier.clone(), mapping))
}

/// `qti-any-n` `any_n`, its variables resolved against `scope`.
fn any_n_of(
    any_n: &AnyN,
    scope: &impl Scope,
    patterns: &Patterns,
) -> Result<Expression, ItemSupportError> {
    Ok(Expression::AnyN {
        min: Parameter::of(&any_n.min, scope)?,
        max: Parameter::of(&any_n.max, scope)?,
        operands: all(&any_n.operands, scope, patterns)?,
    })
}

/// `qti-equal-rounded` `equal`, its variables resolved against `scope`; it
/// rounds to significant figures unless it says otherwise.
fn equal_rounded(
    equal: &EqualRounded,
    scope: &impl Scope,
    patterns: &Patterns,
) -> Result<Expression, ItemSupportError> {
    Ok(Expression::EqualRounded(
        equal
            .rounding_mode
            .unwrap_or(RoundingMode::SignificantFigures),
        Parameter::of(&equal.figures, scope)?,
        two(&equal.operands, scope, patterns)?,
    ))
}

/// `qti-round-to` `round_to`, its variables resolved against `scope`.
fn round_to(
    round_to: &RoundTo,
    scope: &impl Scope,
    patterns: &Patterns,
) -> Result<Expression, ItemSupportError> {
    Ok(Expression::RoundTo(
        round_to.rounding_mode,
        Parameter::of(&round_to.figures, scope)?,
        one(&round_to.operand, scope, patterns)?,
    ))
}

/// `qti-inside` `inside`, its variables resolved against `scope`, or the
/// coordinates of its area when the runtime does not resolve them. Its
/// area is in the coordinate space `scope` gives the variable its operand
/// reads, if its operand is a `qti-variable`.
fn inside(
    inside: &Inside,
    scope: &impl Scope,
    patterns: &Patterns,
) -> Result<Expression, ItemSupportError> {
    let space = match &*inside.operand {
        Model::Variable(variable) => scope.space(&variable.identifier),
        _ => None,
    };
    let area = Area::of(inside.shape, inside.coords.as_str(), space)
        .ok_or_else(|| ItemSupportError::Coordinates(inside.coords.to_string()))?;
    Ok(Expression::Inside(
        area,
        one(&inside.operand, scope, patterns)?,
    ))
}

/// The unary operator `operator` of `operand`.
fn unary(operator: UnaryOperator, operand: Box<Expression>) -> Expression {
    match operator {
        UnaryOperator::IsNull => Expression::IsNull(operand),
        UnaryOperator::Not => Expression::Not(operand),
        UnaryOperator::IntegerToFloat => {
            Expression::Conversion(Conversion::IntegerToFloat, operand)
        }
        UnaryOperator::Round => Expression::Conversion(Conversion::Round, operand),
        UnaryOperator::Truncate => Expression::Conversion(Conversion::Truncate, operand),
        UnaryOperator::ContainerSize => Expression::Container(ContainerOperation::Size(operand)),
        UnaryOperator::Random => Expression::Random(operand),
    }
}

/// The binary operator `operator` of `operands`.
fn binary(operator: BinaryOperator, operands: Box<[Expression; 2]>) -> Expression {
    match operator {
        BinaryOperator::Match => Expression::Match(operands),
        BinaryOperator::Gt => Expression::Comparison(Comparison::Greater, operands),
        BinaryOperator::Gte => Expression::Comparison(Comparison::GreaterOrEqual, operands),
        BinaryOperator::Lt => Expression::Comparison(Comparison::Less, operands),
        BinaryOperator::Lte => Expression::Comparison(Comparison::LessOrEqual, operands),
        BinaryOperator::DurationGte => {
            Expression::Comparison(Comparison::DurationGreaterOrEqual, operands)
        }
        BinaryOperator::DurationLt => Expression::Comparison(Comparison::DurationLess, operands),
        BinaryOperator::Subtract => Expression::Arithmetic(Arithmetic::Subtract, operands),
        BinaryOperator::Divide => Expression::Arithmetic(Arithmetic::Divide, operands),
        BinaryOperator::Power => Expression::Arithmetic(Arithmetic::Power, operands),
        BinaryOperator::IntegerDivide => {
            Expression::Arithmetic(Arithmetic::IntegerDivide, operands)
        }
        BinaryOperator::IntegerModulus => {
            Expression::Arithmetic(Arithmetic::IntegerModulus, operands)
        }
        BinaryOperator::Contains => Expression::Container(ContainerOperation::Contains(operands)),
        BinaryOperator::Member => Expression::Container(ContainerOperation::Member(operands)),
        BinaryOperator::Delete => Expression::Container(ContainerOperation::Delete(operands)),
    }
}

/// The operator `operator` of any number of `operands`.
fn variadic(operator: VariadicOperator, operands: Vec<Expression>) -> Expression {
    match operator {
        VariadicOperator::And => Expression::Connective(Connective::And, operands),
        VariadicOperator::Or => Expression::Connective(Connective::Or, operands),
        VariadicOperator::Gcd => Expression::Divisors(Divisors::Gcd, operands),
        VariadicOperator::Lcm => Expression::Divisors(Divisors::Lcm, operands),
        VariadicOperator::Max => Expression::Aggregate(Aggregate::Max, operands),
        VariadicOperator::Min => Expression::Aggregate(Aggregate::Min, operands),
        VariadicOperator::Product => Expression::Aggregate(Aggregate::Product, operands),
    }
}

/// `operands` in the form the runtime evaluates them.
pub(super) fn all(
    operands: &[Model],
    scope: &impl Scope,
    patterns: &Patterns,
) -> Result<Vec<Expression>, ItemSupportError> {
    operands
        .iter()
        .map(|operand| Expression::of(operand, scope, patterns))
        .collect()
}

/// `operand` in the form the runtime evaluates it.
pub(super) fn one(
    operand: &Model,
    scope: &impl Scope,
    patterns: &Patterns,
) -> Result<Box<Expression>, ItemSupportError> {
    Expression::of(operand, scope, patterns).map(Box::new)
}

/// The two operands `operands` in the form the runtime evaluates them.
fn two(
    [first, second]: &[Model; 2],
    scope: &impl Scope,
    patterns: &Patterns,
) -> Result<Box<[Expression; 2]>, ItemSupportError> {
    Ok(Box::new([
        Expression::of(first, scope, patterns)?,
        Expression::of(second, scope, patterns)?,
    ]))
}
