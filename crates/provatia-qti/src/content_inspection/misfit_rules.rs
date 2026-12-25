//! The rules whose expression can give no value their variable holds: of
//! another cardinality or base type than the variable declares, as an
//! integer is to a float. Such a rule never gives its variable a value, which
//! an author learns here.

use std::fmt;

use crate::diagnostics::Location;
use crate::expression::{
    BinaryOperator, ContainerOperator, Expression, MathFunction, UnaryOperator, VariadicOperator,
};
use crate::item::AssessmentItem;
use crate::processing::{Rule, SetElement, each_rule};
use crate::simple_types::Identifier;
use crate::test::AssessmentTest;
use crate::validate::DeclaredVariables;
use crate::variables::{BaseType, Cardinality};

/// The cardinality and base type of a variable or of the values of an
/// expression, each `None` where the document does not tell it, or where it
/// is that of a record, which has no base type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueType {
    /// The cardinality.
    pub cardinality: Option<Cardinality>,
    /// The base type.
    pub base_type: Option<BaseType>,
}

/// The tokens of the cardinality and the base type, each where it is known:
/// `single float`.
impl fmt::Display for ValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cardinality = self.cardinality.map(Cardinality::token);
        let tokens = cardinality
            .into_iter()
            .chain(self.base_type.map(BaseType::token));
        for (index, token) in tokens.enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            f.write_str(token)?;
        }
        Ok(())
    }
}

/// A rule that sets a variable to a value the variable cannot hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MisfitRule {
    /// The variable the rule sets.
    pub variable: Identifier,
    /// The type the variable declares.
    pub declared: ValueType,
    /// The type of every value of the rule's expression but NULL.
    pub given: ValueType,
    /// Where the rule was read from.
    pub location: Location,
}

impl AssessmentItem {
    /// The rules of the item's template and response processing, in document
    /// order, whose expression gives no value but NULL that the variable
    /// they set, or whose default value or correct response they set, can
    /// hold: "floating point values can not be assigned to integer variables
    /// and vice-versa" (QTI 3.0.1 information model, section 6.39.4). A rule
    /// whose expression the item does not tell the type of, such as a custom
    /// operator, is not among them.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(
    ///     r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
    ///   <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///   <qti-response-processing>
    ///     <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="integer">1</qti-base-value></qti-set-outcome-value>
    ///   </qti-response-processing>
    /// </qti-assessment-item>"#,
    /// )?;
    /// let [rule] = &item.misfit_rules()[..] else { panic!("one rule") };
    /// assert_eq!(rule.variable.as_str(), "SCORE");
    /// assert_eq!(rule.declared.to_string(), "single float");
    /// assert_eq!(rule.given.to_string(), "single integer");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn misfit_rules(&self) -> Vec<MisfitRule> {
        let variables = DeclaredVariables::of(self);
        let types = |identifier: &Identifier| variables.value_type(identifier);
        let mut misfits = Vec::new();
        if let Some(processing) = &self.template_processing {
            add_misfits(&processing.rules, &types, &mut misfits);
        }
        if let Some(processing) = &self.response_processing {
            add_misfits(&processing.rules, &types, &mut misfits);
        }
        misfits
    }
}

impl AssessmentTest {
    /// The rules of the test's outcome processing that
    /// [`AssessmentItem::misfit_rules`] describes. The type of an item's
    /// variable is not the test document's to tell.
    #[must_use]
    pub fn misfit_rules(&self) -> Vec<MisfitRule> {
        let types = |identifier: &Identifier| {
            self.outcome_declarations
                .iter()
                .find(|declaration| declaration.identifier == *identifier)
                .map(|declaration| ValueType {
                    cardinality: Some(declaration.cardinality),
                    base_type: declaration.base_type,
                })
        };
        let mut misfits = Vec::new();
        if let Some(processing) = &self.outcome_processing {
            add_misfits(&processing.rules, &types, &mut misfits);
        }
        misfits
    }
}

/// Adds to `misfits` those of `rules`, and of the rules they hold, that set
/// a variable, whose type `types` tells, to a value it cannot hold.
fn add_misfits<R: Rule>(
    rules: &[R],
    types: &impl Fn(&Identifier) -> Option<ValueType>,
    misfits: &mut Vec<MisfitRule>,
) {
    each_rule(rules, &mut |rule| {
        // A lookup table, and not the expression, gives the value of a
        // qti-lookup-outcome-value.
        let Some((element, set)) = rule.set() else {
            return;
        };
        if element == SetElement::LookupOutcomeValue {
            return;
        }
        let Some(declared) = types(&set.identifier) else {
            return;
        };
        let given = value_type(&set.expression, types);
        if differ(declared.cardinality, given.cardinality)
            || differ(declared.base_type, given.base_type)
        {
            misfits.push(MisfitRule {
                variable: set.identifier.clone(),
                declared,
                given,
                location: set.location,
            });
        }
    });
}

/// Whether both are known, and are not the same.
fn differ<T: Copy + PartialEq>(declared: Option<T>, given: Option<T>) -> bool {
    declared.is_some() && given.is_some() && declared != given
}

/// The type of every value of `expression` but NULL, with the types of
/// variables that `types` tells.
fn value_type(
    expression: &Expression,
    types: &impl Fn(&Identifier) -> Option<ValueType>,
) -> ValueType {
    let of = |operand: &Expression| value_type(operand, types);
    let container = |cardinality, operands: &[Expression]| ValueType {
        cardinality: Some(cardinality),
        base_type: operands.iter().find_map(|operand| of(operand).base_type),
    };
    let base_type = match expression {
        Expression::Variable(read) => return known(types(&read.identifier)),
        Expression::Default(read) | Expression::Correct(read) => {
            return known(types(&read.identifier));
        }
        Expression::TestVariables(read) => {
            return ValueType {
                cardinality: Some(Cardinality::Multiple),
                // A weight makes the values floats.
                base_type: read.base_type.filter(|_| read.weight_identifier.is_none()),
            };
        }
        Expression::OutcomeMaximum(_) | Expression::OutcomeMinimum(_) => {
            return ValueType {
                cardinality: Some(Cardinality::Multiple),
                base_type: Some(BaseType::Float),
            };
        }
        Expression::Container(ContainerOperator::Multiple, operands) => {
            return container(Cardinality::Multiple, operands);
        }
        Expression::Container(ContainerOperator::Ordered, operands) => {
            return container(Cardinality::Ordered, operands);
        }
        Expression::Repeat(repeat) => return container(Cardinality::Ordered, &repeat.operands),
        // The second operand is the container the values are deleted from.
        Expression::Binary(BinaryOperator::Delete, operands) => return of(&operands[1]),
        Expression::Null | Expression::CustomOperator(_) => return known(None),
        Expression::BaseValue(value) => Some(value.base_type()),
        Expression::FieldValue(_) => None,
        Expression::Index(index) => of(&index.operand).base_type,
        Expression::Unary(UnaryOperator::Random, operand) => of(operand).base_type,
        Expression::Sum(operands)
        | Expression::Variadic(
            VariadicOperator::Product | VariadicOperator::Max | VariadicOperator::Min,
            operands,
        ) => number(operands.iter().map(of)),
        Expression::Binary(BinaryOperator::Subtract, operands) => number(operands.iter().map(of)),
        Expression::MapResponse(_)
        | Expression::MapResponsePoint(_)
        | Expression::MathConstant(_)
        | Expression::RandomFloat(_)
        | Expression::RoundTo(_)
        | Expression::StatsOperator(..)
        | Expression::Binary(BinaryOperator::Divide | BinaryOperator::Power, _)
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
        | Expression::Binary(BinaryOperator::IntegerDivide | BinaryOperator::IntegerModulus, _)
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
            _,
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
    ValueType {
        cardinality: Some(Cardinality::Single),
        base_type,
    }
}

/// `value_type`, or the type of which nothing is known.
fn known(value_type: Option<ValueType>) -> ValueType {
    value_type.unwrap_or(ValueType {
        cardinality: None,
        base_type: None,
    })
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
