//! Item references: the items of a test, each with what the test declares
//! about it: variable mappings, weights, and template defaults.

use super::Controls;
use crate::diagnostics::Location;
use crate::expression::Expression;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, Identifiers, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

impl AssessmentItemRef {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let required = attributes.optional(reporter, "required");
        let fixed = attributes.optional(reporter, "fixed");
        let class = attributes.optional(reporter, "class");
        let href = attributes.required(reporter, "href");
        let category = attributes.optional(reporter, "category");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let controls = Controls::read(reporter, &mut children);
        let variable_mappings =
            children.each(reporter, "qti-variable-mapping", VariableMapping::read);
        let weights = children.each(reporter, "qti-weight", Weight::read);
        let template_defaults =
            children.each(reporter, "qti-template-default", TemplateDefault::read);
        children.finish(reporter);
        Ok(Self {
            identifier: identifier?,
            required: required?,
            fixed: fixed?,
            class: class?,
            href: href?,
            category: category?,
            extensions,
            controls: controls?,
            variable_mappings: variable_mappings?,
            weights: weights?,
            template_defaults: template_defaults?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for AssessmentItemRef {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with_optional("required", self.required.as_ref())
            .with_optional("fixed", self.fixed.as_ref())
            .with_optional("class", self.class.as_ref())
            .with("href", &self.href)
            .with_optional("category", self.category.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-assessment-item-ref", attributes, |writer| {
            self.controls.write(writer);
            write::each(writer, &self.variable_mappings);
            write::each(writer, &self.weights);
            write::each(writer, &self.template_defaults);
        });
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

impl VariableMapping {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let source_identifier = attributes.required(reporter, "source-identifier");
        let target_identifier = attributes.required(reporter, "target-identifier");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            source_identifier: source_identifier?,
            target_identifier: target_identifier?,
        })
    }
}

impl WriteXml for VariableMapping {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("source-identifier", &self.source_identifier)
            .with("target-identifier", &self.target_identifier);
        writer.empty("qti-variable-mapping", attributes);
    }
}

/// A `qti-weight`: a factor the test's outcome processing may scale an
/// item's integer or float outcome by, which makes the result a float.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weight {
    /// The identifier by which outcome processing applies the weight.
    pub identifier: Identifier,
    /// The factor.
    pub value: Lexical<f64>,
}

impl Weight {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let value = attributes.required(reporter, "value");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            identifier: identifier?,
            value: value?,
        })
    }
}

impl WriteXml for Weight {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("value", &self.value);
        writer.empty("qti-weight", attributes);
    }
}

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

impl TemplateDefault {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let template_identifier = attributes.required(reporter, "template-identifier");
        attributes.finish(reporter);
        let expression = Expression::read_content_of(reporter, element);
        Ok(Self {
            template_identifier: template_identifier?,
            expression: expression?,
        })
    }
}

impl WriteXml for TemplateDefault {
    fn write(&self, writer: &mut Writer) {
        let attributes =
            WrittenAttributes::new().with("template-identifier", &self.template_identifier);
        writer.elements("qti-template-default", attributes, |writer| {
            self.expression.write(writer);
        });
    }
}
