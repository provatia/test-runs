//! Vendor-defined extensions: the elements of a document whose behaviour a
//! vendor defines, each with where it was read from.

use crate::content::BodyPart;
use crate::diagnostics::Location;
use crate::expression::Expression;
use crate::extension::ExtensionElement;
use crate::item::AssessmentItem;
use crate::processing::{Rule, each_rule};
use crate::simple_types::ExtensionAttribute;
use crate::test::{AssessmentSection, AssessmentTest, Controls, SectionAssembly, SectionMember};
use crate::xml::XML;

crate::enumeration! {
    /// An element whose behaviour a vendor may define, whose token is its
    /// name.
    pub VendorExtensionKind {
        /// An interaction, with content of the vendor's own.
        CustomInteraction = "qti-custom-interaction",
        /// An operator of an expression, which processing evaluates as the
        /// vendor defines.
        CustomOperator = "qti-custom-operator",
        /// A selection of a section's members that carries an attribute or
        /// an element of the vendor's.
        Selection = "qti-selection",
        /// An ordering of a section's members that carries one.
        Ordering = "qti-ordering",
    }
}

/// An element of a document whose behaviour a vendor defines.
#[derive(Debug, Clone, Copy)]
pub struct VendorExtension {
    /// Which element it is.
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
    /// The test's uses of `qti-custom-operator`, and the selections and
    /// orderings a vendor extends ([`SectionAssembly::vendor_extensions`]),
    /// in document order: in the pre-conditions and branch rules of its test
    /// parts, in the sections they define, and in outcome processing. A test
    /// holds no interaction.
    #[must_use]
    pub fn vendor_extensions(&self) -> Vec<VendorExtension> {
        let mut extensions = Vec::new();
        for part in &self.test_parts {
            add_operators_of_controls(&part.controls, &mut extensions);
            for section in part.inline_sections() {
                add_those_of_section(section, &mut extensions);
            }
        }
        if let Some(processing) = &self.outcome_processing {
            add_operators_of_rules(&processing.rules, &mut extensions);
        }
        extensions
    }
}

impl AssessmentSection {
    /// The section document's uses of `qti-custom-operator`, and the
    /// selections and orderings a vendor extends
    /// ([`SectionAssembly::vendor_extensions`]), in document order: those of
    /// the section and of the sections inside it.
    #[must_use]
    pub fn vendor_extensions(&self) -> Vec<VendorExtension> {
        let mut extensions = Vec::new();
        add_those_of_section(self, &mut extensions);
        extensions
    }
}

impl SectionAssembly {
    /// The `qti-selection` and the `qti-ordering`, in document order, that
    /// carry an attribute or an element of a vendor's namespace: the draw is
    /// then the vendor's, which nobody else can make from the attributes of
    /// QTI alone (interpretation INT-132 of the conformance suite). An
    /// attribute of XML's own namespace, such as `xml:lang`, is no vendor's.
    #[must_use]
    pub fn vendor_extensions(&self) -> Vec<VendorExtension> {
        let SectionAssembly::Rules {
            selection,
            ordering,
        } = self
        else {
            return Vec::new();
        };
        let selection = selection
            .iter()
            .filter(|rule| is_a_vendors(&rule.extensions, &rule.content))
            .map(|rule| (VendorExtensionKind::Selection, rule.location));
        let ordering = ordering
            .iter()
            .filter(|rule| is_a_vendors(&rule.extensions, &rule.content))
            .map(|rule| (VendorExtensionKind::Ordering, rule.location));
        selection
            .chain(ordering)
            .map(|(kind, location)| VendorExtension { kind, location })
            .collect()
    }
}

/// Whether `attributes` and `content`, what a rule carries of namespaces
/// other than QTI's, hold anything of a vendor's.
fn is_a_vendors(attributes: &[ExtensionAttribute], content: &[ExtensionElement]) -> bool {
    !content.is_empty()
        || attributes
            .iter()
            .any(|attribute| attribute.namespace.as_deref() != Some(XML))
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

/// Adds to `extensions` those of `section` and of the sections inside it, in
/// document order.
fn add_those_of_section(section: &AssessmentSection, extensions: &mut Vec<VendorExtension>) {
    add_operators_of_controls(&section.controls, extensions);
    extensions.extend(section.assembly.vendor_extensions());
    for member in &section.members {
        match member {
            SectionMember::ItemRef(item_ref) => {
                add_operators_of_controls(&item_ref.controls, extensions);
                for default in &item_ref.template_defaults {
                    add_operators(&default.expression, extensions);
                }
            }
            SectionMember::Section(section) => add_those_of_section(section, extensions),
            SectionMember::SectionRef(_) => {}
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
