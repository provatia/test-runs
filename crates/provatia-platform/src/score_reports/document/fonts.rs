//! The fonts of the documents of score reports, and the setting of their
//! text in lines: each run of text in the font of its script, shaped by
//! `harfrust`, so that Arabic joins, the runs of a line ordered by the
//! Unicode Bidirectional Algorithm (UAX #9).

use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use harfrust::{Direction, FontRef, ShapeOptions, ShaperData, UnicodeBuffer};
use krilla::text::{Font, GlyphId, KrillaGlyph};
use skrifa::MetadataProvider as _;
use thiserror::Error;
use unicode_bidi::{BidiInfo, Level, get_base_direction};

/// The fonts of the document, Regular and static, in the order a letter is
/// looked for in them: Noto Sans, for Latin, Greek, and Cyrillic, Noto Sans
/// JP, Noto Sans KR, and Noto Sans Arabic, which `fonts/fetch-fonts.sh`
/// fetches.
pub(crate) const FONT_FILES: [&str; 4] = [
    "NotoSans-Regular.ttf",
    "NotoSansJP-Regular.otf",
    "NotoSansKR-Regular.otf",
    "NotoSansArabic-Regular.ttf",
];

/// The place in [`FONT_FILES`] of the font that draws a character none
/// has, as the glyph `.notdef`.
const LATIN: usize = 0;

/// The fonts a document is drawn in, read once. Copies share them.
#[derive(Clone)]
pub struct ReportFonts(Arc<[Face]>);

/// A font, with what shapes its text and the characters it has glyphs of.
struct Face {
    data: Arc<Vec<u8>>,
    font: Font,
    shaping: ShaperData,
    /// The code points its character map maps, in ascending order.
    characters: Vec<u32>,
}

impl fmt::Debug for ReportFonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReportFonts").finish_non_exhaustive()
    }
}

/// Why the fonts of the documents cannot be read.
#[derive(Debug, Error)]
pub enum FontError {
    /// A file cannot be read.
    #[error("the font {} cannot be read: {error}; run crates/provatia-platform/fonts/fetch-fonts.sh", path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// Why.
        error: std::io::Error,
    },
    /// A file is not a font.
    #[error("{} is not an OpenType font", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
    },
}

impl ReportFonts {
    /// The fonts of [`FONT_FILES`] in `directory`.
    ///
    /// # Errors
    ///
    /// Returns which file cannot be read, or is not a font.
    pub async fn read(directory: &Path) -> Result<Self, FontError> {
        let directory = directory.to_owned();
        tokio::task::spawn_blocking(move || {
            FONT_FILES
                .iter()
                .map(|file| Face::read(&directory.join(file)))
                .collect::<Result<Arc<[Face]>, FontError>>()
                .map(Self)
        })
        .await
        .unwrap_or_else(|error| std::panic::resume_unwind(error.into_panic()))
    }

    /// Whether they have every letter of `text`.
    pub(super) fn print(&self, text: &str) -> bool {
        let line = self.line(text, 1.0, Level::ltr());
        line.lacking().next().is_none()
    }

    /// The font of `run`.
    pub(super) fn font_of(&self, run: &Run) -> Font {
        self.0[run.face].font.clone()
    }

    /// The font of `character`, of the run whose font is `current`: the
    /// first of [`FONT_FILES`] that has a letter, which is the font of its
    /// script, since Noto Sans has no Han, kana, Hangul, or Arabic, Noto
    /// Sans JP no Hangul or Arabic, and Noto Sans KR no Arabic. Characters
    /// of no script, such as spaces, digits, and punctuation, stay in the
    /// run's font where it has them, so that a run of Arabic is shaped
    /// whole.
    fn face_of(&self, character: char, current: Option<usize>) -> usize {
        let has = |face: usize| self.0[face].has(character);
        let first = || (0..self.0.len()).find(|&face| has(face)).unwrap_or(LATIN);
        if character.is_alphabetic() {
            first()
        } else {
            current.filter(|&face| has(face)).unwrap_or_else(first)
        }
    }

    /// `text` in runs of one font, as ranges in logical order.
    fn by_face(&self, text: &str) -> Vec<(usize, Range<usize>)> {
        let mut runs: Vec<(usize, Range<usize>)> = Vec::new();
        for (index, character) in text.char_indices() {
            let face = self.face_of(character, runs.last().map(|(face, _)| *face));
            let end = index + character.len_utf8();
            match runs.last_mut() {
                Some((current, range)) if *current == face => range.end = end,
                _ => runs.push((face, index..end)),
            }
        }
        runs
    }

    /// `text` on one line of a paragraph whose direction is `base`, in runs
    /// from left to right.
    pub(super) fn line(&self, text: &str, size: f32, base: Level) -> Line {
        let info = BidiInfo::new(text, Some(base));
        let mut runs = Vec::new();
        for paragraph in &info.paragraphs {
            let (levels, visual) = info.visual_runs(paragraph, paragraph.range.clone());
            for range in visual {
                let is_rtl = levels[range.start].is_rtl();
                let mut pieces = self.by_face(&text[range.clone()]);
                if is_rtl {
                    pieces.reverse();
                }
                for (face, piece) in pieces {
                    let start = range.start + piece.start;
                    let end = range.start + piece.end;
                    runs.push(self.shaped(face, &text[start..end], is_rtl, size, start));
                }
            }
        }
        Line { runs }
    }

    /// `text` in one font, shaped.
    fn shaped(&self, face: usize, text: &str, is_rtl: bool, size: f32, start: usize) -> Run {
        let held = &self.0[face];
        let font = FontRef::new(&held.data).expect("the font was read as it is");
        let shaper = held.shaping.shaper(&font).build();
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.set_direction(if is_rtl {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
        buffer.guess_segment_properties();
        let output = shaper.shape(buffer, ShapeOptions::new());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a font has at most 16,384 units per em"
        )]
        let units = shaper.units_per_em() as f32;
        let mut clusters: Vec<usize> = output
            .glyph_infos()
            .iter()
            .map(|info| info.cluster as usize)
            .collect();
        clusters.sort_unstable();
        clusters.dedup();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a glyph's position is a small number of font units"
        )]
        let glyphs: Vec<KrillaGlyph> = output
            .glyph_infos()
            .iter()
            .zip(output.glyph_positions())
            .map(|(info, position)| {
                let cluster = info.cluster as usize;
                // A cluster's text runs to the next cluster's start, whichever
                // the direction its glyphs are in.
                let next = clusters.partition_point(|&other| other <= cluster);
                let end = clusters.get(next).copied().unwrap_or(text.len());
                KrillaGlyph::new(
                    GlyphId::new(info.glyph_id),
                    position.x_advance as f32 / units,
                    position.x_offset as f32 / units,
                    position.y_offset as f32 / units,
                    position.y_advance as f32 / units,
                    cluster..end,
                    None,
                )
            })
            .collect();
        let width = glyphs.iter().map(|glyph| glyph.x_advance * size).sum();
        Run {
            face,
            text: text.to_owned(),
            is_rtl,
            glyphs,
            width,
            start,
        }
    }

    /// `text`, its spaces collapsed, in lines of at most `width` points,
    /// broken between words, and within a word wider than a line; each
    /// line but the last keeps the space after it, so that the words of
    /// two lines are read apart (ISO 32000-1, 14.8.2.5). Every line has the
    /// direction of the first letter of the text that has one (UAX #9, P2
    /// and P3).
    pub(super) fn wrapped(&self, text: &str, size: f32, width: f32) -> Vec<Line> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let base = match get_base_direction(text) {
            unicode_bidi::Direction::Rtl => Level::rtl(),
            unicode_bidi::Direction::Ltr | unicode_bidi::Direction::Mixed => Level::ltr(),
        };
        let fits = |line: &str| self.line(line, size, base).width() <= width;
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in words {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if fits(&longer) {
                line = longer;
                continue;
            }
            if !line.is_empty() {
                lines.push(format!("{line} "));
            }
            // The rest of a word wider than a line, line by line: the most of
            // its characters that fit, and one at least, sought from one on,
            // so that a long word costs no more than its lines.
            let ends: Vec<usize> = word
                .char_indices()
                .map(|(index, character)| index + character.len_utf8())
                .collect();
            let (mut from, mut left) = (0, ends.as_slice());
            loop {
                let is_held = |end: &usize| fits(&word[from..*end]);
                let mut most = 1;
                while most < left.len() && is_held(&left[most - 1]) {
                    most = left.len().min(2 * most);
                }
                let fitting = left[..most].partition_point(is_held).max(1);
                if fitting == left.len() {
                    word[from..].clone_into(&mut line);
                    break;
                }
                lines.push(word[from..left[fitting - 1]].to_owned());
                from = left[fitting - 1];
                left = &left[fitting..];
            }
        }
        lines.push(line);
        lines
            .iter()
            .map(|line| self.line(line, size, base))
            .collect()
    }
}

impl Face {
    /// The font in the file at `path`.
    fn read(path: &Path) -> Result<Self, FontError> {
        let data = std::fs::read(path).map_err(|error| FontError::Unreadable {
            path: path.to_owned(),
            error,
        })?;
        let invalid = || FontError::Invalid {
            path: path.to_owned(),
        };
        let reference = FontRef::new(&data).map_err(|_| invalid())?;
        let shaping = ShaperData::new(&reference);
        let mut characters: Vec<u32> = reference
            .charmap()
            .mappings()
            .map(|(character, _)| character)
            .collect();
        characters.sort_unstable();
        let data = Arc::new(data);
        let font = Font::new(krilla::Data::from(Arc::clone(&data)), 0).ok_or_else(invalid)?;
        Ok(Self {
            data,
            font,
            shaping,
            characters,
        })
    }

    /// Whether the font has a glyph of `character`.
    fn has(&self, character: char) -> bool {
        self.characters.binary_search(&u32::from(character)).is_ok()
    }
}

/// A line of text in runs, each of one font and one direction, in the
/// order drawn from left to right.
#[derive(Debug)]
pub(super) struct Line {
    pub(super) runs: Vec<Run>,
}

impl Line {
    /// Each part of its text that its fonts have no glyph of.
    pub(super) fn lacking(&self) -> impl Iterator<Item = &str> {
        self.runs.iter().flat_map(|run| {
            let absent = GlyphId::new(0);
            let lacking = run
                .glyphs
                .iter()
                .filter(move |glyph| glyph.glyph_id == absent);
            lacking.map(|glyph| &run.text[glyph.text_range.clone()])
        })
    }

    /// Its width, in points.
    pub(super) fn width(&self) -> f32 {
        self.runs.iter().map(|run| run.width).sum()
    }
}

/// Text in one font and one direction, shaped.
#[derive(Debug)]
pub(super) struct Run {
    /// Its font, by its place in [`FONT_FILES`].
    pub(super) face: usize,
    pub(super) text: String,
    pub(super) is_rtl: bool,
    pub(super) glyphs: Vec<KrillaGlyph>,
    /// Its width, in points.
    pub(super) width: f32,
    /// Where it starts in the line's text, by which it is read in logical
    /// order.
    pub(super) start: usize,
}
