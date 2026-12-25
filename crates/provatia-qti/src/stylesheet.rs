//! Stylesheets: the CSS that items, stimuli, tests, and the content in them
//! apply.

use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::MimeType;
use crate::validate::unsafe_markup::Url;
use crate::write::{WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-stylesheet`: a stylesheet that applies to the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stylesheet {
    /// The URI of the stylesheet, relative to the document.
    pub href: String,
    /// Its media type, such as `text/css`.
    pub mime_type: MimeType,
    /// The media it applies to.
    pub media: Option<String>,
    /// The name a browser offers for choosing among alternative stylesheets.
    pub title: Option<String>,
}

impl Stylesheet {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let href = attributes.required(reporter, "href").map(|Url(href)| href);
        let mime_type = attributes.required(reporter, "type");
        let media = attributes.optional(reporter, "media");
        let title = attributes.optional(reporter, "title");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            href: href?,
            mime_type: mime_type?,
            media: media?,
            title: title?,
        })
    }
}

impl WriteXml for Stylesheet {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("href", &self.href)
            .with("type", &self.mime_type)
            .with_optional("media", self.media.as_ref())
            .with_optional("title", self.title.as_ref());
        writer.empty("qti-stylesheet", attributes);
    }
}
