//! The support `text-appearance`: how text is displayed.

use super::support::{AccessMode, read_access_modes, write_access_modes};
use super::vocabulary::{GenericFontFace, HexColor};
use super::{defaulted, empty, pnp_local, unordered, write_defaulted, write_value};
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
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

impl TextAppearance {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let replaces = read_access_modes(reporter, element, &mut children);
        let settings = unordered(reporter, element, children, &[], &[], |reporter, child| {
            Some(match pnp_local(&child.name)? {
                "background-color" => {
                    read::simple_value(reporter, child).map(TextAppearanceSetting::BackgroundColor)
                }
                "font-color" => {
                    read::simple_value(reporter, child).map(TextAppearanceSetting::FontColor)
                }
                "font-size" => defaulted(reporter, child).map(TextAppearanceSetting::FontSize),
                "font-face" => FontFace::read(reporter, child).map(TextAppearanceSetting::FontFace),
                "line-spacing" => {
                    read::simple_value(reporter, child).map(TextAppearanceSetting::LineSpacing)
                }
                "line-height" => {
                    read::simple_value(reporter, child).map(TextAppearanceSetting::LineHeight)
                }
                "letter-spacing" => {
                    read::simple_value(reporter, child).map(TextAppearanceSetting::LetterSpacing)
                }
                "uniform-font-sizing" => {
                    empty(reporter, child);
                    Ok(TextAppearanceSetting::UniformFontSizing)
                }
                "word-spacing" => {
                    read::simple_value(reporter, child).map(TextAppearanceSetting::WordSpacing)
                }
                "word-wrapping" => {
                    empty(reporter, child);
                    Ok(TextAppearanceSetting::WordWrapping)
                }
                _ => return None,
            })
        });
        Ok(Self {
            replaces,
            settings: settings?,
        })
    }
}

impl WriteXml for TextAppearance {
    fn write(&self, writer: &mut Writer) {
        writer.elements("text-appearance", WrittenAttributes::new(), |writer| {
            write_access_modes(writer, &self.replaces);
            for setting in &self.settings {
                match setting {
                    TextAppearanceSetting::BackgroundColor(color) => {
                        write_value(writer, "background-color", color);
                    }
                    TextAppearanceSetting::FontColor(color) => {
                        write_value(writer, "font-color", color);
                    }
                    TextAppearanceSetting::FontSize(size) => {
                        write_defaulted(writer, "font-size", size.as_ref());
                    }
                    TextAppearanceSetting::FontFace(face) => face.write(writer),
                    TextAppearanceSetting::LineSpacing(spacing) => {
                        write_value(writer, "line-spacing", spacing);
                    }
                    TextAppearanceSetting::LineHeight(height) => {
                        write_value(writer, "line-height", height);
                    }
                    TextAppearanceSetting::LetterSpacing(spacing) => {
                        write_value(writer, "letter-spacing", spacing);
                    }
                    TextAppearanceSetting::UniformFontSizing => {
                        writer.empty("uniform-font-sizing", WrittenAttributes::new());
                    }
                    TextAppearanceSetting::WordSpacing(spacing) => {
                        write_value(writer, "word-spacing", spacing);
                    }
                    TextAppearanceSetting::WordWrapping => {
                        writer.empty("word-wrapping", WrittenAttributes::new());
                    }
                }
            }
        });
    }
}

/// A setting of `text-appearance`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAppearanceSetting {
    /// `background-color`: the colour behind text.
    BackgroundColor(HexColor),
    /// `font-color`: the colour of text.
    FontColor(HexColor),
    /// `font-size`, in points; `None` when its element is empty, which
    /// stands for the default 12.0.
    FontSize(Option<Lexical<f64>>),
    /// `font-face`: the font, by its name or its generic kind.
    FontFace(FontFace),
    /// `line-spacing`: the space between lines.
    LineSpacing(Lexical<f64>),
    /// `line-height`: the height of each line.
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

/// `font-face`: the fonts of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    /// The fonts, in the order written: any number of named fonts and one
    /// generic font face (interpretation INT-008 of the conformance suite).
    pub fonts: Vec<Font>,
}

impl FontFace {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let children = Children::new(reporter, element);
        let fonts = unordered(
            reporter,
            element,
            children,
            &["font-name"],
            &["generic-font-face"],
            |reporter, child| {
                Some(match pnp_local(&child.name)? {
                    "font-name" => read::simple_value(reporter, child).map(Font::Name),
                    "generic-font-face" => read::simple_value(reporter, child).map(Font::Generic),
                    _ => return None,
                })
            },
        );
        Ok(Self { fonts: fonts? })
    }
}

impl WriteXml for FontFace {
    fn write(&self, writer: &mut Writer) {
        writer.elements("font-face", WrittenAttributes::new(), |writer| {
            for font in &self.fonts {
                match font {
                    Font::Name(name) => write_value(writer, "font-name", name),
                    Font::Generic(face) => write_value(writer, "generic-font-face", face),
                }
            }
        });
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
