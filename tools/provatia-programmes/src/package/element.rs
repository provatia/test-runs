//! The XML that the writer writes: each element on a line of its own, with
//! the elements it holds below it, two spaces further in.

use std::fmt::{self, Display, Formatter};

/// An element.
#[derive(Debug, Clone)]
pub(super) struct Element {
    /// Its name and its attributes, as its start tag has them.
    tag: String,
    content: Content,
}

/// What an element holds.
#[derive(Debug, Clone)]
enum Content {
    /// XML on the line of the element, such as a sentence with a gap.
    Line(String),
    Elements(Vec<Element>),
}

/// The element of the start tag `tag` that holds nothing.
pub(super) fn empty(tag: impl Into<String>) -> Element {
    element(tag, [])
}

/// The element of the start tag `tag` that holds the XML `line`.
pub(super) fn line(tag: impl Into<String>, line: impl Display) -> Element {
    Element {
        tag: tag.into(),
        content: Content::Line(line.to_string()),
    }
}

/// The element of the start tag `tag` that holds `elements`.
pub(super) fn element(
    tag: impl Into<String>,
    elements: impl IntoIterator<Item = Element>,
) -> Element {
    Element {
        tag: tag.into(),
        content: Content::Elements(elements.into_iter().collect()),
    }
}

/// The XML document of the element `root`.
pub(super) fn document(root: &Element) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{root}")
}

impl Display for Element {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.write(formatter, 0)
    }
}

impl Element {
    /// Writes the element to `formatter`, `indent` spaces in.
    fn write(&self, formatter: &mut Formatter<'_>, indent: usize) -> fmt::Result {
        let Self { tag, content } = self;
        let name = tag.split_whitespace().next().unwrap_or_default();
        write!(formatter, "{:indent$}<{tag}", "")?;
        match content {
            Content::Line(line) => writeln!(formatter, ">{line}</{name}>"),
            Content::Elements(elements) if elements.is_empty() => writeln!(formatter, "/>"),
            Content::Elements(elements) => {
                writeln!(formatter, ">")?;
                for element in elements {
                    element.write(formatter, indent + 2)?;
                }
                writeln!(formatter, "{:indent$}</{name}>", "")
            }
        }
    }
}
