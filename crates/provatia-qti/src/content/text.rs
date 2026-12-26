//! Elements of text: paragraphs, headings, phrases, links, quotations,
//! bidirectional text, and ruby annotations.

use crate::content::html::mixed_element;
use crate::content::{CommonAttributes, Direction, Inline};
use crate::element::element;
use crate::element::read::Reporter;
use crate::element::unsafe_markup::Url;
use crate::simple_types::MimeType;
use crate::xml::{Element, QTI};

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

element!(part A [href as Url, mime_type = "type", ..attributes] mixed { content in TEXT });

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

element!(part Q [cite as Url, ..attributes] mixed { content in TEXT });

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

element!(part Bdo [title, ..attributes] mixed { content in BDO } checked by reject_unset_direction);

/// Reports a `bdo` that sets no direction: "Authors must specify the dir
/// attribute on this tag" and "The auto value must not be specified" (QTI
/// 3.0.1 information model, section 5.11).
fn reject_unset_direction(reporter: &mut Reporter, bdo: &Element) {
    let direction = bdo.attribute(None, "dir");
    if direction.is_none_or(|direction| direction.value == Direction::Auto.token()) {
        reporter.report(
            bdo.position,
            "bdo needs the attribute dir, with the value ltr or rtl",
        );
    }
}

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

element!(part Rtc [..attributes] mixed { content in RTC } checked by reject_mixed_ruby_texts);

/// Reports an `rtc` that holds phrasing elements beside `rt` elements.
fn reject_mixed_ruby_texts(reporter: &mut Reporter, rtc: &Element) {
    let (texts, phrasing): (Vec<&Element>, Vec<_>) = rtc
        .elements()
        .partition(|child| child.name.is(Some(QTI), "rt"));
    if !texts.is_empty() && !phrasing.is_empty() {
        reporter.report(
            rtc.position,
            format!(
                "{} holds both rt elements and phrasing elements; it holds one or the other",
                rtc.qualified
            ),
        );
    }
}
