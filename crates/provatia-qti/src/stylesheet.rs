//! Stylesheets: the CSS that items, stimuli, tests, and the content in them
//! apply.

use crate::element::element;
use crate::element::unsafe_markup::Url;
use crate::simple_types::MimeType;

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

element!(Stylesheet = "qti-stylesheet" [href as Url, mime_type = "type", media, title] {});
