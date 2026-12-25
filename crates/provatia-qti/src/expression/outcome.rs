//! The expressions used only in outcome processing, which read the item
//! sessions of a test (QTI 3.0.1 information model, section 2.11.2).

use crate::diagnostics::Location;
use crate::element::read::{Attributes, Children, Read, Reporter};
use crate::element::write::{Writer, WrittenAttributes};
use crate::element::{AttributeGroup, ElementType, attribute_group, element};
use crate::simple_types::{Identifier, Identifiers};
use crate::variables::BaseType;
use crate::xml::Element;

/// The items of a test that an expression of outcome processing reads: on
/// its own, the items `qti-number-correct`, `qti-number-incorrect`,
/// `qti-number-presented`, `qti-number-responded`, or `qti-number-selected`
/// counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSubset {
    /// The section whose items, including those of its sub-sections, are
    /// read; absent means every item.
    pub section_identifier: Option<Identifier>,
    /// Only items in one of these categories are read.
    pub include_category: Option<Identifiers>,
    /// Items in any of these categories are not read.
    pub exclude_category: Option<Identifiers>,
    /// Where the expression was read from.
    pub location: Location,
}

attribute_group!(ItemSubset at location [
    section_identifier, include_category, exclude_category
]);

impl ElementType for ItemSubset {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let subset = AttributeGroup::read(reporter, &mut attributes);
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        subset
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        writer.empty(name, self.written(WrittenAttributes::new()));
    }
}

/// `qti-test-variables`: the values of an item variable across the items of
/// a test, or of one of its sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestVariables {
    /// The items whose values are collected, and where the expression was
    /// read from.
    pub items: ItemSubset,
    /// The item variable whose values are collected.
    pub variable_identifier: Identifier,
    /// The weight of the item reference that multiplies each integer or
    /// float, 1 where the reference declares none of this name; absent
    /// leaves the values as they are.
    pub weight_identifier: Option<Identifier>,
    /// The base type of the values collected; absent means integer and
    /// float.
    pub base_type: Option<BaseType>,
}

element!(TestVariables [..items, variable_identifier, weight_identifier, base_type] {});

/// `qti-outcome-maximum` or `qti-outcome-minimum`: the declared normal
/// maximum or minimum of an outcome variable across the items of a test,
/// or of one of its sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutcomeBound {
    /// The items whose bounds are collected, and where the expression was
    /// read from.
    pub items: ItemSubset,
    /// The outcome variable whose bound is collected.
    pub outcome_identifier: Identifier,
    /// The weight of the item reference that multiplies each bound, 1 where
    /// the reference declares none of this name; absent leaves the bounds as
    /// they are.
    pub weight_identifier: Option<Identifier>,
}

element!(OutcomeBound [..items, outcome_identifier, weight_identifier] {});
