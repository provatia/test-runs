//! The most work evaluating an expression can take, found when it is built,
//! from which a test tells whether its outcome processing gives the same
//! outcomes however often it ran before.

use provatia_qti::{BaseType, Identifier, VariableValue};

use super::work::{self, MAX_WORK};
use super::{ContainerOperation, Expression, ItemSubsetExpression};

/// What an expression evaluates, at most: each value an expression gives
/// takes no more units of work to copy than those its variables, constants,
/// and item subsets give take together.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Extent {
    /// The expressions evaluated, itself included.
    expressions: u64,
    /// The units of work that copying the values of its variables,
    /// constants, and item subsets takes, a single value counted as one.
    values: u64,
}

impl Extent {
    /// The extent of `expression` in a test of at most `items` items, each
    /// of whose variables `bounded` says holds at most one value and no
    /// text. `None` for an expression that draws from the random source, and
    /// for one whose work depends on more than its extent: one that repeats
    /// its operands, matches a pattern, searches a container, maps a
    /// response, tests an area, or reads a container or text, whose length
    /// nothing bounds.
    pub(crate) fn of(
        expression: &Expression,
        items: u64,
        bounded: &impl Fn(&Identifier) -> bool,
    ) -> Option<Self> {
        let values = match expression {
            Expression::RandomInteger(_)
            | Expression::RandomFloat(_)
            | Expression::Random(_)
            | Expression::PatternMatch(..)
            | Expression::MapResponse(..)
            | Expression::MapResponsePoint(..)
            | Expression::Inside(..)
            | Expression::Container(
                ContainerOperation::Repeat(..) | ContainerOperation::Contains(_),
            ) => return None,
            Expression::BaseValue(single) => {
                let units = work::units(&VariableValue::Single(single.clone()));
                u64::try_from(units).ok()?.saturating_add(1)
            }
            Expression::Variable(identifier)
            | Expression::WeightedVariable(identifier, _)
            | Expression::Correct(identifier)
            | Expression::Default(identifier) => {
                if !bounded(identifier) {
                    return None;
                }
                1
            }
            Expression::Items(ItemSubsetExpression::Values {
                base_type: Some(base_type),
                ..
            }) if holds_text(*base_type) => return None,
            Expression::Items(
                ItemSubsetExpression::Bound { .. } | ItemSubsetExpression::Values { .. },
            ) => items,
            _ => 1,
        };
        expression.operands().iter().try_fold(
            Self {
                expressions: 1,
                values,
            },
            |extent, operand| Some(extent.and(Self::of(operand, items, bounded)?)),
        )
    }

    /// What this and `other` evaluate together.
    pub(crate) fn and(self, other: Self) -> Self {
        Self {
            expressions: self.expressions.saturating_add(other.expressions),
            values: self.values.saturating_add(other.values),
        }
    }

    /// Whether a run that evaluates it once is sure to stay within its work
    /// ([`super::Work`]): each expression takes one unit, and one more for
    /// each value it gives.
    pub(crate) fn fits(self) -> bool {
        self.values
            .saturating_add(1)
            .saturating_mul(self.expressions)
            <= MAX_WORK
    }
}

/// Whether a value of `base_type` holds text, whose length nothing bounds.
pub(crate) fn holds_text(base_type: BaseType) -> bool {
    match base_type {
        BaseType::DirectedPair
        | BaseType::File
        | BaseType::Identifier
        | BaseType::Pair
        | BaseType::String
        | BaseType::Uri => true,
        BaseType::Boolean
        | BaseType::Duration
        | BaseType::Float
        | BaseType::Integer
        | BaseType::Point => false,
    }
}
