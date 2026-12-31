//! Item references: the items of a test, each with what the test declares
//! about it: variable mappings, weights, and template defaults.

use std::collections::BTreeMap;

use super::Controls;
use crate::diagnostics::Location;
use crate::element::element;
use crate::expression::Expression;
use crate::simple_types::{ExtensionAttribute, Identifier, Identifiers, Lexical};

/// A `qti-assessment-item-ref`: an item of the test, by reference to its
/// document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentItemRef {
    /// The reference's identifier, which names the item within the test.
    pub identifier: Identifier,
    /// Whether a selection must include it; absent means false.
    pub required: Option<Lexical<bool>>,
    /// Whether ordering keeps it in place; absent means false.
    pub fixed: Option<Lexical<bool>>,
    /// Its classes, as written.
    pub class: Option<String>,
    /// The URI of the item document, relative to the test document. Unlike
    /// the URLs of content, it is not checked for a scripting scheme: it
    /// names a document of the package and is never given to a browser.
    pub href: String,
    /// The categories of the item, which outcome processing can select by.
    pub category: Option<Identifiers>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// How the item is delivered; the item session control it declares
    /// overrides its sections'.
    pub controls: Controls,
    /// The names under which the item's outcome variables are known to the
    /// test's outcome processing.
    pub variable_mappings: Vec<VariableMapping>,
    /// The weights the test's outcome processing may scale the item's
    /// outcomes by.
    pub weights: Vec<Weight>,
    /// The values the test gives the item's template variables in place of
    /// their defaults.
    pub template_defaults: Vec<TemplateDefault>,
    /// Where the reference was read from.
    pub location: Location,
}

element!(AssessmentItemRef at location = "qti-assessment-item-ref" [
    identifier, required, fixed, class, href, category, ..extensions
] { controls, variable_mappings, weights, template_defaults });

impl AssessmentItemRef {
    /// The outcome variable of the item behind each name that a variable
    /// mapping gives, by that name. Of two mappings to one name, the first
    /// gives it (interpretation INT-160).
    #[must_use]
    pub fn mapped_outcomes(&self) -> BTreeMap<&Identifier, &Identifier> {
        let mappings = self.variable_mappings.iter().rev();
        mappings
            .map(|mapping| (&mapping.target_identifier, &mapping.source_identifier))
            .collect()
    }
}

/// A `qti-variable-mapping`: an outcome variable of an item, known to the
/// test's outcome processing by another name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableMapping {
    /// The outcome variable as the item declares it.
    pub source_identifier: Identifier,
    /// The name outcome processing knows it by.
    pub target_identifier: Identifier,
}

element!(VariableMapping = "qti-variable-mapping" [source_identifier, target_identifier] {});

/// A `qti-weight`: a factor the test's outcome processing may scale an
/// item's integer or float outcome by, which makes the result a float.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weight {
    /// The identifier by which outcome processing applies the weight.
    pub identifier: Identifier,
    /// The factor.
    pub value: Lexical<f64>,
    /// Where the weight was read from.
    pub location: Location,
}

element!(Weight at location = "qti-weight" [identifier, value] {});

/// A `qti-template-default`: a value for a template variable of an item,
/// computed by the test, that replaces the variable's default. In a linear
/// test part it is computed just before the item's first attempt, and in a
/// nonlinear one when the part starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateDefault {
    /// The item's template variable.
    pub template_identifier: Identifier,
    /// The expression that computes its value.
    pub expression: Expression,
}

element!(TemplateDefault = "qti-template-default" [template_identifier] { expression });
