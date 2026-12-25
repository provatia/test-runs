//! The expressions used only in outcome processing, which read the item
//! sessions of a test (QTI 3.0.1 information model, section 2.11.2).

use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Identifiers};
use crate::variables::BaseType;
use crate::write::WrittenAttributes;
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

impl ItemSubset {
    /// Reads an expression whose only attributes select its items.
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let subset = Self::read_attributes(reporter, &mut attributes);
        finish(reporter, attributes);
        subset
    }

    pub(super) fn attributes(&self) -> WrittenAttributes<'_> {
        WrittenAttributes::new()
            .with_optional("section-identifier", self.section_identifier.as_ref())
            .with_optional("include-category", self.include_category.as_ref())
            .with_optional("exclude-category", self.exclude_category.as_ref())
    }

    /// Reads the attributes of an expression that select its items.
    fn read_attributes(reporter: &mut Reporter, attributes: &mut Attributes<'_>) -> Read<Self> {
        let section_identifier = attributes.optional(reporter, "section-identifier");
        let include_category = attributes.optional(reporter, "include-category");
        let exclude_category = attributes.optional(reporter, "exclude-category");
        Ok(Self {
            section_identifier: section_identifier?,
            include_category: include_category?,
            exclude_category: exclude_category?,
            location: Location::of(attributes.element()),
        })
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

impl TestVariables {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let items = ItemSubset::read_attributes(reporter, &mut attributes);
        let variable_identifier = attributes.required(reporter, "variable-identifier");
        let weight_identifier = attributes.optional(reporter, "weight-identifier");
        let base_type = attributes.optional(reporter, "base-type");
        finish(reporter, attributes);
        Ok(Self {
            items: items?,
            variable_identifier: variable_identifier?,
            weight_identifier: weight_identifier?,
            base_type: base_type?,
        })
    }

    pub(super) fn attributes(&self) -> WrittenAttributes<'_> {
        self.items
            .attributes()
            .with("variable-identifier", &self.variable_identifier)
            .with_optional("weight-identifier", self.weight_identifier.as_ref())
            .with_optional("base-type", self.base_type)
    }
}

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

impl OutcomeBound {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let items = ItemSubset::read_attributes(reporter, &mut attributes);
        let outcome_identifier = attributes.required(reporter, "outcome-identifier");
        let weight_identifier = attributes.optional(reporter, "weight-identifier");
        finish(reporter, attributes);
        Ok(Self {
            items: items?,
            outcome_identifier: outcome_identifier?,
            weight_identifier: weight_identifier?,
        })
    }

    pub(super) fn attributes(&self) -> WrittenAttributes<'_> {
        self.items
            .attributes()
            .with("outcome-identifier", &self.outcome_identifier)
            .with_optional("weight-identifier", self.weight_identifier.as_ref())
    }
}

/// Reports the attributes not read, and any content, which these
/// expressions do not allow.
fn finish(reporter: &mut Reporter, attributes: Attributes<'_>) {
    let element = attributes.element();
    attributes.finish(reporter);
    Children::new(reporter, element).finish(reporter);
}
