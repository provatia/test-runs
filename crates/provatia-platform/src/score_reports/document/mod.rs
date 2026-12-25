//! The PDF document of a score report (`specs/platform/score-reports`
//! "Report downloaded by its candidate" and "Accessibility of the report
//! document"): one A4 page, tagged (ISO 32000-1, 14.8), with its text drawn
//! as text in the fonts of [`fonts`], of which krilla embeds the glyphs the
//! page uses, and its QR code.
//!
//! Every word is the platform's, in the language the browser names, and the
//! two dates in the time zone it names (`request.rs`, `strings.rs`); the
//! values, the number, and the addresses come from the report. A run drawn
//! right to left holds its text in logical order as its replacement text
//! (14.9.4), which is what a reader extracts and speaks.

pub mod fonts;
pub(crate) mod request;
mod strings;
#[cfg(test)]
mod tests;

use std::num::NonZeroU16;

use krilla::Document;
use krilla::error::KrillaError;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::surface::Surface;
use krilla::tagging::{
    ContentTag, Identifier, SpanTag, TableHeaderScope, Tag, TagGroup, TagKind, TagTree,
};
use qrcode::{Color, EcLevel, QrCode};

use self::fonts::Line;
pub use self::fonts::{FontError, ReportFonts};
pub(crate) use self::request::{DocumentRequest, Printed};
use super::Held;

/// An A4 page (ISO 216, 210 by 297 mm), in points of 1/72 inch.
const PAGE_WIDTH: f32 = 595.28;
const PAGE_HEIGHT: f32 = 841.89;
/// The margin of the page, 20 mm, in points.
const MARGIN: f32 = 56.69;
/// The width within the margins, in points.
const CONTENT_WIDTH: f32 = PAGE_WIDTH - 2.0 * MARGIN;
/// The width of the column of the labels, in points.
const LABELS: f32 = 140.0;
/// The space between a label and its value, and between the QR code and
/// what stands beside it, in points.
const GAP: f32 = 12.0;
/// The side of the QR code, its quiet zone included, in points.
const QR_SIDE: f32 = 150.0;
/// The modules of white around the QR code, as the printed page draws them.
const QUIET_ZONE: usize = 4;
/// The height of a line, in sizes of its font.
const LEADING: f32 = 1.3;
/// The sizes of the text, in points, before it is made smaller to fit.
const HEADING: f32 = 22.0;
const SUBHEADING: f32 = 13.0;
const BODY: f32 = 11.0;
const SMALL: f32 = 10.0;
/// What each try makes the text smaller by, and the tries, after which the
/// page holds 38 % of the text's first size; the strings of each language
/// and the bounds of a report's values keep the page within them.
const SHRINK: f32 = 0.85;
const MAX_SHRINKS: i32 = 6;

/// The report a document is drawn of.
#[derive(Debug)]
pub(crate) struct Report<'a> {
    pub(crate) number: &'a str,
    pub(crate) held: &'a Held,
    /// The address of its lookup page.
    pub(crate) page: &'a str,
    /// The address of the organisation's report keys.
    pub(crate) keys: &'a str,
    /// What its QR code holds, and whether that is its signed statement.
    pub(crate) qr_code: &'a str,
    pub(crate) statement_in_qr_code: bool,
}

/// The PDF document of `report`, as `request` asks it to be printed, in
/// `fonts`.
///
/// # Errors
///
/// Returns krilla's error, as of a font it cannot embed.
pub(crate) fn render(
    fonts: &ReportFonts,
    report: &Report<'_>,
    request: &Printed,
) -> Result<Vec<u8>, KrillaError> {
    let blocks = laid_out(fonts, report, request);
    let mut document = Document::new();
    let mut tree = TagTree::new().with_lang(Some(request.language.clone()));
    let mut page = document.start_page_with(
        PageSettings::from_wh(PAGE_WIDTH, PAGE_HEIGHT).expect("an A4 page has a positive size"),
    );
    let mut surface = page.surface();
    for block in &blocks {
        tree.push(draw(&mut surface, fonts, block));
    }
    surface.finish();
    page.finish();
    document.set_metadata(
        Metadata::new()
            .title(format!(
                "{} {}",
                request.strings.title,
                grouped(report.number)
            ))
            .language(request.language.clone()),
    );
    document.set_tag_tree(tree);
    document.finish()
}

/// The blocks of the document of `report`, their text made smaller until
/// they end within the page's margin, [`MAX_SHRINKS`] times at most.
fn laid_out(fonts: &ReportFonts, report: &Report<'_>, request: &Printed) -> Vec<Block> {
    let mut scale = 1.0;
    let mut blocks = compose(fonts, report, request, scale);
    for _ in 0..MAX_SHRINKS {
        if bottom(&blocks) <= PAGE_HEIGHT - MARGIN {
            break;
        }
        scale *= SHRINK;
        blocks = compose(fonts, report, request, scale);
    }
    blocks
}

/// A part of the page, laid out.
#[derive(Debug)]
enum Block {
    /// A heading or a paragraph.
    Text(Role, Vec<Placed>),
    /// Labels beside their values, a row each, and whether the value is
    /// written by staff or is the candidate's name, of a language nobody
    /// stated, and likewise the label.
    Table(Vec<Row>),
    /// The QR code, from `top`, its dark modules as rectangles, described
    /// by `alt`.
    Figure {
        alt: String,
        top: f32,
        squares: Vec<Rect>,
    },
}

/// What a block of text is.
#[derive(Debug, Clone)]
enum Role {
    /// A heading of a level, and its text.
    Heading(u16, String),
    Paragraph,
}

/// A row of a table: a label and its value, each in a language of its own
/// where it is not the document's.
#[derive(Debug)]
struct Row {
    label: Cell,
    value: Cell,
}

#[derive(Debug)]
struct Cell {
    /// Whether its language is unknown, as of text staff wrote, or is the
    /// document's.
    is_unknown_language: bool,
    lines: Vec<Placed>,
}

/// A line where it is drawn: the start of its baseline, from the page's top
/// left corner, and its size.
#[derive(Debug)]
struct Placed {
    x: f32,
    baseline: f32,
    size: f32,
    line: Line,
}

/// The blocks of the document of `report`, their text at `scale` of its
/// size, in the order read.
fn compose(fonts: &ReportFonts, report: &Report<'_>, request: &Printed, scale: f32) -> Vec<Block> {
    let strings = request.strings;
    let held = report.held;
    let mut page = Composing {
        fonts,
        scale,
        top: MARGIN,
        blocks: Vec::new(),
    };
    page.text(
        Role::Heading(1, strings.title.to_owned()),
        strings.title,
        HEADING,
    );
    page.text(
        Role::Paragraph,
        &format!("{}: {}", strings.number, grouped(report.number)),
        SUBHEADING,
    );
    page.table(vec![
        (
            strings.organization,
            held.organization_name.clone(),
            false,
            true,
        ),
        (
            strings.examination,
            held.examination_title.clone(),
            false,
            true,
        ),
        (strings.name, held.name.clone(), false, true),
        (strings.reference, held.reference.clone(), false, true),
        (
            strings.entry_number,
            held.entry_number.to_string(),
            false,
            false,
        ),
        (
            strings.completed,
            request.completed_on.clone(),
            false,
            false,
        ),
    ]);
    page.text(
        Role::Heading(2, strings.scores.to_owned()),
        strings.scores,
        SUBHEADING,
    );
    page.table(
        held.outcomes
            .iter()
            .map(|outcome| {
                (
                    outcome.label.as_deref().unwrap_or(strings.score),
                    request.value_of(outcome),
                    outcome.label.is_some(),
                    false,
                )
            })
            .collect(),
    );
    page.text(
        Role::Paragraph,
        &format!("{}: {}", strings.issued, request.issued_on),
        BODY,
    );
    let verified = if report.statement_in_qr_code {
        strings.verified
    } else {
        strings.verified_on_page
    };
    page.figure(
        strings.qr_code,
        report.qr_code,
        &[
            verified.to_owned(),
            format!("{}: {}", strings.page, report.page),
            format!("{}: {}", strings.keys, report.keys),
        ],
    );
    page.blocks
}

/// The page as its blocks are laid out, from the top down.
struct Composing<'a> {
    fonts: &'a ReportFonts,
    /// What the text's sizes are multiplied by.
    scale: f32,
    /// Where the next block begins, in points from the top of the page.
    top: f32,
    blocks: Vec<Block>,
}

impl Composing<'_> {
    /// `text` in lines of at most `within` points from `top`, at `x`, and
    /// the depth they take.
    fn set(&self, text: &str, size: f32, (x, top): (f32, f32), within: f32) -> (Vec<Placed>, f32) {
        let size = size * self.scale;
        let lines: Vec<Placed> = self
            .fonts
            .wrapped(text, size, within)
            .into_iter()
            .enumerate()
            .map(|(index, line)| Placed {
                x,
                #[expect(clippy::cast_precision_loss, reason = "a page holds few lines")]
                baseline: top + size + index as f32 * size * LEADING,
                size,
                line,
            })
            .collect();
        #[expect(clippy::cast_precision_loss, reason = "a page holds few lines")]
        let depth = lines.len() as f32 * size * LEADING;
        (lines, depth)
    }

    /// A heading or a paragraph of `text`.
    fn text(&mut self, role: Role, text: &str, size: f32) {
        let (lines, depth) = self.set(text, size, (MARGIN, self.top), CONTENT_WIDTH);
        self.top += depth + size * self.scale;
        self.blocks.push(Block::Text(role, lines));
    }

    /// A table of `rows`, each a label, its value, and whether each is of a
    /// language nobody stated.
    fn table(&mut self, rows: Vec<(&str, String, bool, bool)>) {
        let rows = rows
            .into_iter()
            .map(|(label, value, is_label_written, is_value_written)| {
                let (labels, label_depth) = self.set(label, BODY, (MARGIN, self.top), LABELS - GAP);
                let (values, value_depth) = self.set(
                    &value,
                    BODY,
                    (MARGIN + LABELS, self.top),
                    CONTENT_WIDTH - LABELS,
                );
                self.top += label_depth.max(value_depth) + 4.0 * self.scale;
                Row {
                    label: Cell {
                        is_unknown_language: is_label_written,
                        lines: labels,
                    },
                    value: Cell {
                        is_unknown_language: is_value_written,
                        lines: values,
                    },
                }
            })
            .collect();
        self.top += GAP * self.scale;
        self.blocks.push(Block::Table(rows));
    }

    /// The QR code of `held`, described by `alt`, with a paragraph of each
    /// of `beside` at its right.
    fn figure(&mut self, alt: &str, held: &str, beside: &[String]) {
        self.blocks.push(Block::Figure {
            alt: alt.to_owned(),
            top: self.top,
            squares: squares_of(held, self.top),
        });
        let mut top = self.top;
        for text in beside {
            let (lines, depth) = self.set(
                text,
                SMALL,
                (MARGIN + QR_SIDE + GAP, top),
                CONTENT_WIDTH - QR_SIDE - GAP,
            );
            top += depth + SMALL * self.scale / 2.0;
            self.blocks.push(Block::Text(Role::Paragraph, lines));
        }
        self.top = top.max(self.top + QR_SIDE);
    }
}

/// How far down the page `blocks` reach, in points.
fn bottom(blocks: &[Block]) -> f32 {
    let lines = |lines: &[Placed]| {
        lines
            .iter()
            .map(|placed| placed.baseline + placed.size * (LEADING - 1.0))
            .fold(0.0, f32::max)
    };
    blocks
        .iter()
        .map(|block| match block {
            Block::Text(_, placed) => lines(placed),
            Block::Table(rows) => rows
                .iter()
                .map(|row| lines(&row.label.lines).max(lines(&row.value.lines)))
                .fold(0.0, f32::max),
            Block::Figure { top, .. } => top + QR_SIDE,
        })
        .fold(0.0, f32::max)
}

/// Draws `block` on `surface`, and returns the group of its structure.
fn draw(surface: &mut Surface<'_>, fonts: &ReportFonts, block: &Block) -> TagGroup {
    match block {
        Block::Text(role, lines) => {
            let tag: TagKind = match role {
                Role::Heading(level, title) => Tag::Hn(
                    NonZeroU16::new(*level).expect("a heading's level is 1 or more"),
                    Some(title.clone()),
                )
                .into(),
                Role::Paragraph => Tag::P.into(),
            };
            with_children(tag, draw_lines(surface, fonts, lines))
        }
        Block::Table(rows) => {
            let mut table = TagGroup::new(Tag::Table);
            // The empty language, of text whose language nobody stated
            // (14.9.2.2).
            let language = |cell: &Cell| cell.is_unknown_language.then(String::new);
            for row in rows {
                let label = with_children(
                    Tag::TH(TableHeaderScope::Row)
                        .with_lang(language(&row.label))
                        .into(),
                    draw_lines(surface, fonts, &row.label.lines),
                );
                let value = with_children(
                    Tag::TD.with_lang(language(&row.value)).into(),
                    draw_lines(surface, fonts, &row.value.lines),
                );
                table.push(TagGroup::with_children(
                    Tag::TR,
                    vec![label.into(), value.into()],
                ));
            }
            table
        }
        Block::Figure { alt, squares, .. } => {
            let identifier = surface.start_tagged(ContentTag::Other);
            let mut path = PathBuilder::new();
            for square in squares {
                path.push_rect(*square);
            }
            surface.set_fill(Some(Fill::default()));
            if let Some(path) = path.finish() {
                surface.draw_path(&path);
            }
            surface.end_tagged();
            with_children(Tag::Figure(Some(alt.clone())).into(), vec![identifier])
        }
    }
}

/// The group of `tag` holding `identifiers`.
fn with_children(tag: TagKind, identifiers: Vec<Identifier>) -> TagGroup {
    TagGroup::with_children(tag, identifiers.into_iter().map(Into::into).collect())
}

/// Draws `lines`, each run marked as content of its own, and returns the
/// identifiers of the runs in the order they are read: line by line, and
/// in a line by where each run starts in its text.
fn draw_lines(surface: &mut Surface<'_>, fonts: &ReportFonts, lines: &[Placed]) -> Vec<Identifier> {
    let mut read = Vec::new();
    for placed in lines {
        let mut x = placed.x;
        let mut drawn = Vec::new();
        for run in &placed.line.runs {
            let span = SpanTag::empty().with_actual_text(run.is_rtl.then_some(run.text.as_str()));
            let identifier = surface.start_tagged(ContentTag::Span(span));
            surface.draw_glyphs(
                Point::from_xy(x, placed.baseline),
                &run.glyphs,
                fonts.font_of(run),
                &run.text,
                placed.size,
                false,
            );
            surface.end_tagged();
            drawn.push((run.start, identifier));
            x += run.width;
        }
        drawn.sort_by_key(|(start, _)| *start);
        read.extend(drawn.into_iter().map(|(_, identifier)| identifier));
    }
    read
}

/// The dark modules of the QR code of `text`, at the error correction level
/// M (`specs/platform/score-reports` "QR code of a report"), as rectangles,
/// a run of them in a row as one, in a square of [`QR_SIDE`] whose top left
/// corner is at the margin and `top`, its quiet zone within it.
fn squares_of(text: &str, top: f32) -> Vec<Rect> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M)
        .expect("a QR code at the level M holds the 2,331 bytes a report gives it at most");
    let modules = code.width();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a QR code has at most 177 modules a side"
    )]
    let side = QR_SIDE / (modules + 2 * QUIET_ZONE) as f32;
    let mut squares = Vec::new();
    for row in 0..modules {
        let mut column = 0;
        while column < modules {
            if code[(column, row)] == Color::Light {
                column += 1;
                continue;
            }
            let start = column;
            while column < modules && code[(column, row)] == Color::Dark {
                column += 1;
            }
            #[expect(
                clippy::cast_precision_loss,
                reason = "a QR code has at most 177 modules a side"
            )]
            squares.extend(Rect::from_xywh(
                MARGIN + (QUIET_ZONE + start) as f32 * side,
                top + (QUIET_ZONE + row) as f32 * side,
                (column - start) as f32 * side,
                side,
            ));
        }
    }
    squares
}

/// `number` in the groups of four it is printed in.
fn grouped(number: &str) -> String {
    number
        .as_bytes()
        .chunks(4)
        .map(|group| String::from_utf8_lossy(group).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}
