//! Vendor-defined extensions: the uses in a document of the elements whose
//! behaviour QTI leaves to a vendor, each with where it was read from.

use crate::content::BodyPart;
use crate::diagnostics::Location;
use crate::expression::Expression;
use crate::item::AssessmentItem;
use crate::processing::{Rule, each_rule};
use crate::test::{AssessmentSection, AssessmentTest, Controls, Member};

crate::enumeration! {
    /// An element whose behaviour QTI leaves to a vendor, whose token is its
    /// name.
    pub VendorExtensionKind {
        /// An interaction, with content of the vendor's own.
        CustomInteraction = "qti-custom-interaction",
        /// An operator of an expression, which processing evaluates as the
        /// vendor defines.
        CustomOperator = "qti-custom-operator",
    }
}

/// A use of an element whose behaviour QTI leaves to a vendor.
#[derive(Debug, Clone, Copy)]
pub struct VendorExtension {
    /// Whether it is a custom interaction or a custom operator.
    pub kind: VendorExtensionKind,
    /// Where it was read from.
    pub location: Location,
}

impl AssessmentItem {
    /// The item's uses of `qti-custom-interaction` and
    /// `qti-custom-operator`, in document order: the custom operators of
    /// template processing, the custom interactions of the body, then the
    /// custom operators of response processing.
    #[must_use]
    pub fn vendor_extensions(&self) -> Vec<VendorExtension> {
        let mut extensions = Vec::new();
        if let Some(processing) = &self.template_processing {
            add_operators_of_rules(&processing.rules, &mut extensions);
        }
        if let Some(body) = &self.item_body {
            body.visit(|part| {
                if let BodyPart::CustomInteraction(interaction) = part {
                    extensions.push(VendorExtension {
                        kind: VendorExtensionKind::CustomInteraction,
                        location: interaction.location,
                    });
                }
            });
        }
        if let Some(processing) = &self.response_processing {
            add_operators_of_rules(&processing.rules, &mut extensions);
        }
        extensions
    }
}

impl AssessmentTest {
    /// The test's uses of `qti-custom-operator`, in document order: in the
    /// pre-conditions and branch rules of its test parts, of the sections
    /// they define, and of their item references, in an item reference's
    /// template defaults, and in outcome processing. A test holds no
    /// interaction.
    #[must_use]
    pub fn vendor_extensions(&self) -> Vec<VendorExtension> {
        let mut extensions = Vec::new();
        for part in &self.test_parts {
            add_operators_of_controls(&part.controls, &mut extensions);
            for section in part.inline_sections() {
                add_operators_of_section(section, &mut extensions);
            }
        }
        if let Some(processing) = &self.outcome_processing {
            add_operators_of_rules(&processing.rules, &mut extensions);
        }
        extensions
    }
}

impl AssessmentSection {
    /// The section document's uses of `qti-custom-operator`, in document
    /// order: in the pre-conditions and branch rules of the section, of the
    /// sections inside it, and of their item references, and in an item
    /// reference's template defaults.
    #[must_use]
    pub fn vendor_extensions(&self) -> Vec<VendorExtension> {
        let mut extensions = Vec::new();
        add_operators_of_section(self, &mut extensions);
        extensions
    }
}

/// Adds to `extensions` the custom operators of `rules` and of the rules
/// they hold, in document order.
fn add_operators_of_rules<'r, R: Rule + 'r>(
    rules: impl IntoIterator<Item = &'r R>,
    extensions: &mut Vec<VendorExtension>,
) {
    each_rule(rules, &mut |rule| {
        for expression in rule.expressions() {
            add_operators(expression, extensions);
        }
    });
}

/// Adds to `extensions` the custom operators of the controls of `section`,
/// of its members, and of the sections inside it, in document order.
fn add_operators_of_section(section: &AssessmentSection, extensions: &mut Vec<VendorExtension>) {
    add_operators_of_controls(&section.controls, extensions);
    for member in section.members_with_fallbacks() {
        match member {
            Member::ItemRef(item_ref) => {
                add_operators_of_controls(&item_ref.controls, extensions);
                for default in &item_ref.template_defaults {
                    add_operators(&default.expression, extensions);
                }
            }
            Member::Section(section) => add_operators_of_section(section, extensions),
            Member::SectionRef(_) => {}
        }
    }
}

/// Adds to `extensions` the custom operators of the pre-conditions and
/// branch rules of `controls`, in document order.
fn add_operators_of_controls(controls: &Controls, extensions: &mut Vec<VendorExtension>) {
    let pre_conditions = controls.pre_conditions.iter().map(|pre| &pre.expression);
    let branch_rules = controls
        .branch_rules
        .iter()
        .map(|branch| &branch.expression);
    for expression in pre_conditions.chain(branch_rules) {
        add_operators(expression, extensions);
    }
}

/// Adds to `extensions` the custom operators `expression` is or holds.
fn add_operators(expression: &Expression, extensions: &mut Vec<VendorExtension>) {
    expression.visit(&mut |expression| {
        if let Expression::CustomOperator(operator) = expression {
            extensions.push(VendorExtension {
                kind: VendorExtensionKind::CustomOperator,
                location: operator.location,
            });
        }
    });
}
