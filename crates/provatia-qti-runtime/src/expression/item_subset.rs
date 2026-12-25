//! The expressions of outcome processing that read a subset of the items of
//! a test: `qti-number-correct`, `qti-number-incorrect`,
//! `qti-number-presented`, `qti-number-responded`, `qti-number-selected`,
//! `qti-outcome-maximum`, `qti-outcome-minimum`, and `qti-test-variables`
//! (QTI 3.0.1 information model, section 2.11.2). A test session gives
//! their values.

use provatia_qti::expression::ItemSubset;
use provatia_qti::{BaseType, Identifier};

/// An expression of outcome processing over a subset of a test's items.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ItemSubsetExpression {
    /// The number of the items of a subset that are in a state.
    Count(Count, ItemSubset),
    /// The declared normal maximum or minimum of an outcome variable across
    /// the items of a subset, each weighted.
    Bound {
        /// Whether the expression gives the normal maximum.
        maximum: bool,
        items: ItemSubset,
        outcome: Identifier,
        weight: Option<Identifier>,
    },
    /// The values of an item variable across the items of a subset, each
    /// weighted.
    Values {
        items: ItemSubset,
        variable: Identifier,
        weight: Option<Identifier>,
        base_type: Option<BaseType>,
    },
}

/// The items of a subset a `qti-number-*` counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Count {
    /// Items whose every response variable matches its correct response.
    Correct,
    /// Items attempted, with a response variable that does not match its
    /// correct response.
    Incorrect,
    /// Items attempted at least once.
    Presented,
    /// Items attempted with a response that differs from its default.
    Responded,
    /// Items selected for presentation.
    Selected,
}
