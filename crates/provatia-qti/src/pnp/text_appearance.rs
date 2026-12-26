//! The support `text-appearance`: how text is displayed.

use super::support::AccessMode;
use super::vocabulary::{GenericFontFace, HexColor};
use super::{SettingValue, choice, unordered};
use crate::element::read::{Children, Read, Reporter};
use crate::element::write::Writer;
use crate::element::{ChildField, ElementType, element};
use crate::simple_types::Lexical;
use crate::xml::Element;

/// `text-appearance`: how text is displayed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextAppearance {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// The settings, in the order written, at most one of each.
    pub settings: Vec<TextAppearanceSetting>,
}

element!(TextAppearance = "text-appearance" [] { replaces, settings });

/// A setting of `text-appearance`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAppearanceSetting {
    /// `background-color`: the colour behind text.
    BackgroundColor(HexColor),
    /// `font-color`: the colour of text.
    FontColor(HexColor),
    /// `font-size`, below 6 as a multiple of the default size and from 6 in
    /// points (interpretation INT-103 of the conformance suite); `None` when
    /// its element is empty, which stands for the default 12.0.
    FontSize(Option<Lexical<f64>>),
    /// `font-face`: the font, by its name or its generic kind.
    FontFace(FontFace),
    /// `line-spacing`: the space between lines, as a multiple of the default
    /// (interpretation INT-076).
    LineSpacing(Lexical<f64>),
    /// `line-height`: the height of each line, as a multiple of the default
    /// (interpretation INT-076).
    LineHeight(Lexical<f64>),
    /// `letter-spacing`, in points.
    LetterSpacing(Lexical<f64>),
    /// `uniform-font-sizing`: one font size throughout.
    UniformFontSizing,
    /// `word-spacing`, in points.
    WordSpacing(Lexical<f64>),
    /// `word-wrapping`: lines break between words.
    WordWrapping,
}

choice!(TextAppearanceSetting {
    BackgroundColor(color) = "background-color",
    FontColor(color) = "font-color",
    FontSize(size) = "font-size",
    FontFace(face) = "font-face",
    LineSpacing(spacing) = "line-spacing",
    LineHeight(height) = "line-height",
    LetterSpacing(spacing) = "letter-spacing",
    UniformFontSizing = "uniform-font-sizing",
    WordSpacing(spacing) = "word-spacing",
    WordWrapping = "word-wrapping",
});

impl ChildField for Vec<TextAppearanceSetting> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        unordered(reporter, children, &[], &[], TextAppearanceSetting::read)
    }
}

/// `font-face`: the fonts of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    /// The fonts, in the order written: any number of named fonts and one
    /// generic font face (interpretation INT-008 of the conformance suite).
    pub fonts: Vec<Font>,
}

element!(FontFace [] { fonts });

impl SettingValue for FontFace {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        ElementType::read(reporter, element)
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        ElementType::write_as(self, writer, name);
    }
}

/// A font of `font-face`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Font {
    /// `font-name`: a font by its name.
    Name(String),
    /// `generic-font-face`: a font by its generic kind, such as serif.
    Generic(GenericFontFace),
}

choice!(Font {
    Name(name) = "font-name",
    Generic(face) = "generic-font-face",
});

impl ChildField for Vec<Font> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        unordered(
            reporter,
            children,
            &["font-name"],
            &["generic-font-face"],
            Font::read,
        )
    }
}
