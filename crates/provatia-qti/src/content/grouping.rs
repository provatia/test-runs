//! Elements that group content: divisions, sections, lists, quotations,
//! disclosure widgets, and figures.

use crate::content::html::{HtmlElement, mixed_element};
use crate::content::text::{HtmlText, PhrasingElement};
use crate::content::walk::{walk_fields, walk_variants};
use crate::content::{self, CommonAttributes, ContentModel, FlowStatic};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::Lexical;
use crate::write::{self, Writer, WrittenAttributes};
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

impl HtmlElement for List {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let mut children = Children::new(reporter, element);
        let items = children.each(reporter, "li", FlowElement::read);
        children.finish(reporter);
        Ok(Self {
            attributes: attributes?,
            items: items?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        writer.elements(
            name,
            self.attributes.written(WrittenAttributes::new()),
            |writer| {
                for item in &self.items {
                    item.write(writer, "li");
                }
            },
        );
    }
}

walk_fields!(part List { items });

/// A `dl`: a description list, of terms and their descriptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptionList {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Its terms and descriptions, in order.
    pub items: Vec<DescriptionListItem>,
}

impl HtmlElement for DescriptionList {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let mut children = Children::new(reporter, element);
        let mut items = Vec::with_capacity(element.content.len());
        while let Some(child) = children
            .next_if(|name| read::qti_local(name).is_some_and(|local| matches!(local, "dt" | "dd")))
        {
            items.push(match child.name.local.as_str() {
                "dt" => HtmlText::read(reporter, child).map(DescriptionListItem::Dt),
                _ => FlowElement::read(reporter, child).map(DescriptionListItem::Dd),
            });
        }
        children.finish(reporter);
        Ok(Self {
            attributes: attributes?,
            items: read::all(items)?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        writer.elements(
            name,
            self.attributes.written(WrittenAttributes::new()),
            |writer| {
                for item in &self.items {
                    match item {
                        DescriptionListItem::Dt(term) => term.write(writer, "dt"),
                        DescriptionListItem::Dd(description) => description.write(writer, "dd"),
                    }
                }
            },
        );
    }
}

walk_fields!(part DescriptionList { items });

/// An item of a description list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DescriptionListItem {
    /// `dt`: a term.
    Dt(HtmlText),
    /// `dd`: a description.
    Dd(FlowElement),
}

walk_variants!(DescriptionListItem { Dt, Dd });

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

impl HtmlElement for BlockQuote {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let cite = super::read_url(reporter, &mut attributes, "cite");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::GROUPING);
        Ok(Self {
            cite: cite?,
            attributes: common?,
            content: content?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("cite", self.cite.as_ref());
        content::write_mixed(writer, name, attributes, &self.attributes, &self.content);
    }
}

walk_fields!(part BlockQuote { content });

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

impl HtmlElement for Details {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let open = attributes.optional(reporter, "open");
        let common = CommonAttributes::read(reporter, attributes);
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

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("open", self.open.as_ref());
        writer.elements(name, self.attributes.written(attributes), |writer| {
            self.summary.write(writer, "summary");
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
