//! Template content, which an item's template variables show or hide, and
//! printed variables, which show the value of a variable.

use crate::catalog::CatalogInfo;
use crate::content::walk::walk_fields;
use crate::content::{self, CommonAttributes, ContentModel, FlowStatic, Inline, ShowHide};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Language, Lexical, NumberOrVariable};
use crate::stylesheet::Stylesheet;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-template-inline`: inline content shown or hidden by the value of
/// a template variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateInline {
    /// The template variable whose value controls the content.
    pub template_identifier: Identifier,
    /// Whether a match shows or hides the content; absent means shows.
    pub show_hide: Option<ShowHide>,
    /// The value of the template variable that matches the content.
    pub identifier: Identifier,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and inline elements, in document order.
    pub content: Vec<Inline>,
    /// Where the template content was read from.
    pub location: Location,
}

impl TemplateInline {
    /// Reads `element`, whose content is mixed content that `model` admits:
    /// that of a template inline of an item body or of a rubric block.
    pub(crate) fn read(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let template_identifier = attributes.required(reporter, "template-identifier");
        let show_hide = attributes.optional(reporter, "show-hide");
        let identifier = attributes.required(reporter, "identifier");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, model);
        Ok(Self {
            template_identifier: template_identifier?,
            show_hide: show_hide?,
            identifier: identifier?,
            attributes: common?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for TemplateInline {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("template-identifier", &self.template_identifier)
            .with_optional("show-hide", self.show_hide)
            .with("identifier", &self.identifier);
        content::write_mixed(
            writer,
            "qti-template-inline",
            attributes,
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part TemplateInline { content });

/// A `qti-template-block`: a block shown or hidden by the value of a
/// template variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateBlock {
    /// The template variable whose value controls the content.
    pub template_identifier: Identifier,
    /// Whether a match shows or hides the content; absent means shows.
    pub show_hide: Option<ShowHide>,
    /// The value of the template variable that matches the content.
    pub identifier: Identifier,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The stylesheets that apply to the content.
    pub stylesheets: Vec<Stylesheet>,
    /// The content of its `qti-content-body`, when it has one.
    pub content_body: Option<Vec<FlowStatic>>,
    /// Alternative content for elements of the block.
    pub catalog_info: Option<CatalogInfo>,
    /// Where the template content was read from.
    pub location: Location,
}

impl TemplateBlock {
    /// Reads `element`, whose content body is mixed content that `model`
    /// admits: that of a template block of an item body or of a rubric
    /// block.
    pub(crate) fn read(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let template_identifier = attributes.required(reporter, "template-identifier");
        let show_hide = attributes.optional(reporter, "show-hide");
        let identifier = attributes.required(reporter, "identifier");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let content_body = content::read_content_body(reporter, &mut children, model);
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        children.finish(reporter);
        Ok(Self {
            template_identifier: template_identifier?,
            show_hide: show_hide?,
            identifier: identifier?,
            attributes: common?,
            stylesheets: stylesheets?,
            content_body: content_body.transpose()?,
            catalog_info: catalog_info?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for TemplateBlock {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("template-identifier", &self.template_identifier)
            .with_optional("show-hide", self.show_hide)
            .with("identifier", &self.identifier);
        writer.elements(
            "qti-template-block",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, &self.stylesheets);
                if let Some(content_body) = &self.content_body {
                    content::write_content_body(writer, content_body);
                }
                if let Some(catalog_info) = &self.catalog_info {
                    catalog_info.write(writer);
                }
            },
        );
    }
}

walk_fields!(part TemplateBlock {
    stylesheets,
    content_body,
    catalog_info
});

/// A `qti-printed-variable`: the value of an outcome or template variable,
/// shown where the element stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintedVariable {
    /// The element's identifier, unique in the document.
    pub id: Option<Identifier>,
    /// Its classes, as written.
    pub class: Option<String>,
    /// Its language, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// A label for authoring tools.
    pub label: Option<String>,
    /// The URI against which relative URIs resolve, as `xml:base`.
    pub xml_base: Option<String>,
    /// The variable whose value is shown.
    pub identifier: Identifier,
    /// The format in which an integer or float value is converted to text.
    pub format: Option<String>,
    /// The base in which an integer is shown; absent means 10.
    pub base: Option<NumberOrVariable<i64>>,
    /// Which value of an ordered container is shown, counted from 1; absent
    /// means every value.
    pub index: Option<NumberOrVariable<i64>>,
    /// Whether a float value is shown in power form; absent means false.
    pub power_form: Option<Lexical<bool>>,
    /// The field of a record whose value is shown.
    pub field: Option<String>,
    /// The text between the values of a container; absent means `;`.
    pub delimiter: Option<String>,
    /// The text between a field of a record and its value; absent means
    /// `=`.
    pub mapping_indicator: Option<String>,
    /// Where the printed variable was read from.
    pub location: Location,
}

impl PrintedVariable {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let id = attributes.optional(reporter, "id");
        let class = attributes.optional(reporter, "class");
        let xml_lang = attributes.optional_xml(reporter, "lang");
        let label = attributes.optional(reporter, "label");
        let xml_base = super::read_xml_base(reporter, &mut attributes);
        let identifier = attributes.required(reporter, "identifier");
        let format = attributes.optional(reporter, "format");
        let base = attributes.optional(reporter, "base");
        let index = attributes.optional(reporter, "index");
        let power_form = attributes.optional(reporter, "power-form");
        let field = attributes.optional(reporter, "field");
        let delimiter = attributes.optional(reporter, "delimiter");
        let mapping_indicator = attributes.optional(reporter, "mapping-indicator");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            id: id?,
            class: class?,
            xml_lang: xml_lang?,
            label: label?,
            xml_base: xml_base?,
            identifier: identifier?,
            format: format?,
            base: base?,
            index: index?,
            power_form: power_form?,
            field: field?,
            delimiter: delimiter?,
            mapping_indicator: mapping_indicator?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for PrintedVariable {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("id", self.id.as_ref())
            .with_optional("class", self.class.as_ref())
            .with_optional("xml:lang", self.xml_lang.as_ref())
            .with_optional("label", self.label.as_ref())
            .with_optional("xml:base", self.xml_base.as_ref())
            .with("identifier", &self.identifier)
            .with_optional("format", self.format.as_ref())
            .with_optional("base", self.base.as_ref())
            .with_optional("index", self.index.as_ref())
            .with_optional("power-form", self.power_form.as_ref())
            .with_optional("field", self.field.as_ref())
            .with_optional("delimiter", self.delimiter.as_ref())
            .with_optional("mapping-indicator", self.mapping_indicator.as_ref());
        writer.empty("qti-printed-variable", attributes);
    }
}

walk_fields!(part PrintedVariable {});
