//! Elements that group content: divisions, sections, lists, quotations,
//! disclosure widgets, and figures.

use crate::content::html::mixed_element;
use crate::content::text::{HtmlText, PhrasingElement};
use crate::content::walk::walk_fields;
use crate::content::{self, CommonAttributes, ContentModel, FlowStatic};
use crate::element::read::{Attributes, Children, Read, Reporter};
use crate::element::unsafe_markup::Url;
use crate::element::write::{self, Writer, WrittenAttributes};
use crate::element::{AttributeGroup, ElementType, element, elements};
use crate::simple_types::Lexical;
use crate::xml::Element;

mixed_element! {
    /// A `div`: a block without meaning of its own.
    Div(Flow) in DIV
}

mixed_element! {
    /// An element of flow content, with no attributes of its own: the
    /// sectioning elements `article`, `aside`, `footer`, `header`, `nav`, and
    /// `section`, and `caption`, `dd`, `figcaption`, `label`, and `li`.
    FlowElement(Flow) in FLOW
}

/// An `ol` or a `ul`: a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its `li` elements, in order.
    pub items: Vec<FlowElement>,
}

element!(part List [..attributes] { items = "li" });

/// A `dl`: a description list, of terms and their descriptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptionList {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its terms and descriptions, in order.
    pub items: Vec<DescriptionListItem>,
}

element!(part DescriptionList [..attributes] { items });

/// An item of a description list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DescriptionListItem {
    /// `dt`: a term.
    Dt(HtmlText),
    /// `dd`: a description.
    Dd(FlowElement),
}

elements!(part DescriptionListItem, "dt or dd" { Dt = "dt", Dd = "dd" });

/// A `blockquote`: a quotation from another source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockQuote {
    /// The URI of the source of the quotation.
    pub cite: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The blocks and inline content, in document order.
    pub content: Vec<FlowStatic>,
}

element!(part BlockQuote [cite as Url, ..attributes] mixed { content in GROUPING });

mixed_element! {
    /// A `bdi`: text isolated from the direction of the text around it.
    Bdi(FlowStatic) in GROUPING
}

/// A `details`: a disclosure widget, whose summary is shown and whose
/// further content is shown when it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    /// Whether it is open at first.
    pub open: Option<Lexical<bool>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its `summary`.
    pub summary: PhrasingElement,
    /// The blocks and inline elements after the summary, in document order.
    pub content: Vec<FlowStatic>,
}

impl ElementType for Details {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let open = attributes.optional(reporter, "open");
        let common = CommonAttributes::read(reporter, &mut attributes);
        let mut children = Children::new(reporter, element);
        let summary = match children.optional("summary") {
            Some(summary) => PhrasingElement::read(reporter, summary),
            None => reporter.reject(
                element.position,
                format!("{} needs a summary first", element.qualified),
            ),
        };
        let content = content::read_remaining(reporter, children, element, ContentModel::GROUPING);
        Ok(Self {
            open: open?,
            attributes: common?,
            summary: summary?,
            content: content?,
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("open", self.open.as_ref());
        writer.elements(name, self.attributes.written(attributes), |writer| {
            self.summary.write_as(writer, "summary");
            write::each(writer, &self.content);
        });
    }
}

walk_fields!(part Details { summary, content });

mixed_element! {
    /// A `figure`: self-contained content, such as an illustration, with
    /// `figcaption` elements among its content.
    Figure(FlowStatic) in FIGURE
}
