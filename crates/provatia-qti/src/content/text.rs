//! Elements of text: paragraphs, headings, phrases, links, quotations,
//! bidirectional text, and ruby annotations.

use crate::content::html::{HtmlElement, HtmlInline, mixed_element};
use crate::content::walk::walk_fields;
use crate::content::{self, CommonAttributes, ContentModel, Direction, Inline};
use crate::read::{Attributes, Read, Reporter};
use crate::simple_types::MimeType;
use crate::validate::unsafe_markup::Url;
use crate::write::{Writer, WrittenAttributes};
use crate::xml::Element;

mixed_element! {
    /// An element of text, with no attributes of its own: the type of `p`,
    /// `em`, the headings, and the other elements the XSD gives
    /// `HTMLTextDType`, and of `dt`.
    HtmlText(Inline) in TEXT
}

/// An `a`: a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A {
    /// The URI it links to.
    pub href: String,
    /// The media type of what it links to.
    pub mime_type: Option<MimeType>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The inline content, in document order.
    pub content: Vec<Inline>,
}

impl HtmlElement for A {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let href = attributes.required(reporter, "href").map(|Url(href)| href);
        let mime_type = attributes.optional(reporter, "type");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::TEXT);
        Ok(Self {
            href: href?,
            mime_type: mime_type?,
            attributes: common?,
            content: content?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with("href", &self.href)
            .with_optional("type", self.mime_type.as_ref());
        content::write_mixed(writer, name, attributes, &self.attributes, &self.content);
    }
}

walk_fields!(part A { content });

/// A `q`: a quotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Q {
    /// The URI of the source of the quotation.
    pub cite: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The inline content, in document order.
    pub content: Vec<Inline>,
}

impl HtmlElement for Q {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let cite = super::read_url(reporter, &mut attributes, "cite");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::TEXT);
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

walk_fields!(part Q { content });

/// A `bdo`: text whose direction `dir` sets, overriding the bidirectional
/// algorithm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bdo {
    /// Advisory information about the text.
    pub title: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The inline content, in document order.
    pub content: Vec<Inline>,
}

impl HtmlElement for Bdo {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let title = attributes.optional(reporter, "title");
        let common = CommonAttributes::read(reporter, attributes);
        // "Authors must specify the dir attribute on this tag" and "The auto
        // value must not be specified" (QTI 3.0.1 information model, section
        // 5.11).
        if let Ok(common) = &common
            && !matches!(common.dir, Some(Direction::Ltr | Direction::Rtl))
        {
            reporter.report(
                element.position,
                "bdo needs the attribute dir, with the value ltr or rtl",
            );
        }
        let content = content::read_mixed(reporter, element, ContentModel::BDO);
        Ok(Self {
            title: title?,
            attributes: common?,
            content: content?,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with_optional("title", self.title.as_ref());
        content::write_mixed(writer, name, attributes, &self.attributes, &self.content);
    }
}

walk_fields!(part Bdo { content });

mixed_element! {
    /// An element of HTML5 phrasing content, with no attributes of its own:
    /// `rb`, `rp`, `rt`, and `summary`.
    PhrasingElement(Inline) in PHRASING_CONTENT
}

mixed_element! {
    /// A `ruby`: base text and the ruby annotations of its pronunciation or
    /// meaning, as `rb`, `rp`, `rt`, and `rtc` elements in its content.
    Ruby(Inline) in RUBY_CONTENT
}

/// An `rtc`: a container of ruby texts, holding either phrasing elements or
/// `rt` elements, with text among either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rtc {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and elements, in document order.
    pub content: Vec<Inline>,
}

impl HtmlElement for Rtc {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let content: Vec<Inline> = content::read_mixed(reporter, element, ContentModel::RTC)?;
        let is_rt = |inline: &&Inline| matches!(inline, Inline::Html(HtmlInline::Rt(_)));
        let is_text = |inline: &&Inline| matches!(inline, Inline::Text(_));
        if content.iter().any(|inline| is_rt(&inline))
            && content
                .iter()
                .any(|inline| !is_rt(&inline) && !is_text(&inline))
        {
            return reporter.reject(
                element.position,
                format!(
                    "{} holds both rt elements and phrasing elements; it holds one or the other",
                    element.qualified
                ),
            );
        }
        Ok(Self {
            attributes: attributes?,
            content,
        })
    }

    fn write(&self, writer: &mut Writer, name: &str) {
        content::write_mixed(
            writer,
            name,
            WrittenAttributes::new(),
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part Rtc { content });
