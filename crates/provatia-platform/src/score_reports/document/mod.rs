//! The PDF document of a score report (`specs/platform/score-reports`
//! "Report downloaded by its candidate" and "Accessibility of the report
//! document"): one A4 page, tagged (ISO 32000-1, 14.8), with its text drawn
//! as text in the fonts of [`fonts`], of which krilla embeds the glyphs the
//! page uses, and its QR code. The reports of an examination are such pages
//! [`joined`] to one document, before which stand those that list who has none
//! ([`missing`]).
//!
//! Every word is the platform's, in the language the browser names, and the
//! dates in the time zone it names (`request.rs`, `strings.rs`); the
//! values, the number, and the addresses come from the report. A run drawn
//! right to left holds its text in logical order as its replacement text
//! (14.9.4), which is what a reader extracts and speaks.

pub(crate) mod fonts;
mod joined;
mod missing;
pub(crate) mod request;
mod strings;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use krilla::Document;
use krilla::error::KrillaError;
use krilla::geom::{PathBuilder, Point, Transform};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::Stroke;
use krilla::surface::Surface;
use krilla::tagging::{
    ContentTag, Identifier, SpanTag, TableHeaderScope, Tag, TagGroup, TagKind, TagTree,
};
use qrcode::{Color, EcLevel, QrCode};

use self::fonts::Line;
pub use self::fonts::ReportFonts;
pub(crate) use self::joined::Joined;
pub(crate) use self::missing::{MOST_ROWS, Missing, Reason, render_missing};
pub(crate) use self::request::{DocumentRequest, Printed, ReportsRequest};
use self::strings::Words;
use super::Held;

/// An A4 page (ISO 216, 210 by 297 mm), in points of 1/72 inch.
const PAGE_WIDTH: f32 = 595.28;
const PAGE_HEIGHT: f32 = 841.89;
/// The margin of the page, 20 mm, in points.
const MARGIN: f32 = 56.69;
/// The width within the margins, in points.
const CONTENT_WIDTH: f32 = PAGE_WIDTH - 2.0 * MARGIN;
/// The space between two columns, and between the QR code and what stands
/// beside it, in points.
const GAP: f32 = 12.0;
/// Where a column of a table begins, and how wide it is, in points.
type Column = (f32, f32);
/// How wide the labels of a table are, in points: as its widest is, within
/// these.
const MIN_LABELS: f32 = 140.0 - GAP;
const MAX_LABELS: f32 = 320.0 - GAP;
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
/// What each try makes the text smaller by, until the page holds it.
const SHRINK: f32 = 0.85;

/// The report a document is drawn of.
#[derive(Debug)]
pub(crate) struct Report<'a> {
    pub(crate) number: &'a str,
    /// The number of the report it took the place of, if any.
    pub(crate) replaces: Option<&'a str>,
    pub(crate) held: &'a Held,
    /// The address of its lookup page.
    pub(crate) page: &'a str,
    /// The address of the organisation's report keys.
    pub(crate) keys: &'a str,
    /// What its QR code holds, and whether that is its signed statement.
    pub(crate) qr_code: &'a str,
    pub(crate) statement_in_qr_code: bool,
}

/// Why a page is not drawn.
#[derive(Debug)]
pub(crate) enum NotDrawn {
    /// It holds these letters, which none of the fonts has.
    Letters(String),
    /// krilla failed, as on a font that it cannot embed.
    Failed(KrillaError),
}

/// The PDF document of `report`, as `request` asks it to be printed, in
/// `fonts`: whole, or as a page of that of the reports of the examination
/// titled `whole`.
///
/// # Errors
///
/// Returns why it is not drawn.
pub(crate) fn render(
    fonts: &ReportFonts,
    report: &Report<'_>,
    request: &Printed,
    whole: Option<&str>,
) -> Result<Vec<u8>, NotDrawn> {
    let blocks = laid_out(fonts, report, request);
    let title = whole.map_or_else(
        || format!("{} {}", request.strings.title, grouped(report.number)),
        |examination| title_of_all(request.strings, examination),
    );
    written(fonts, &blocks, title, &request.language)
}

/// The title of the document of the reports of `examination`.
fn title_of_all(strings: &Words, examination: &str) -> String {
    format!("{}: {examination}", strings.title)
}

/// The PDF document, titled `title`, of the one page that holds `blocks`, whose
/// strings are in `language`.
fn written(
    fonts: &ReportFonts,
    blocks: &[Block],
    title: String,
    language: &str,
) -> Result<Vec<u8>, NotDrawn> {
    let lines = blocks.iter().flat_map(lines_of);
    let lacking: BTreeSet<&str> = lines.flat_map(|placed| placed.line.lacking()).collect();
    if !lacking.is_empty() {
        return Err(NotDrawn::Letters(lacking.into_iter().collect()));
    }
    let mut document = Document::new();
    let mut tree = TagTree::new().with_lang(Some(language.to_owned()));
    let mut page = document.start_page_with(
        PageSettings::from_wh(PAGE_WIDTH, PAGE_HEIGHT).expect("an A4 page has a positive size"),
    );
    let mut surface = page.surface();
    for block in blocks {
        tree.push(draw(&mut surface, fonts, block));
    }
    surface.finish();
    page.finish();
    document.set_metadata(Metadata::new().title(title).language(language.to_owned()));
    document.set_tag_tree(tree);
    document.finish().map_err(NotDrawn::Failed)
}

/// The blocks of the document of `report`, their text made smaller until
/// they end within the page's margin, as the QR code alone does.
fn laid_out(fonts: &ReportFonts, report: &Report<'_>, request: &Printed) -> Vec<Block> {
    let mut scale = 1.0;
    loop {
        let blocks = compose(fonts, report, request, scale);
        if bottom(&blocks) <= PAGE_HEIGHT - MARGIN {
            return blocks;
        }
        scale *= SHRINK;
    }
}

/// A part of the page, laid out.
enum Block {
    /// A heading or a paragraph.
    Text(Role, Vec<Placed>),
    /// The cells of each row.
    Table(Vec<Vec<Cell>>),
    /// A QR code, from `top`, described by `alt`.
    Figure { alt: String, top: f32, code: QrCode },
}

/// What a block of text is.
#[derive(Debug, Clone)]
enum Role {
    /// A heading of a level, and its text.
    Heading(u16, String),
    Paragraph,
}

/// A cell of a table.
#[derive(Debug)]
struct Cell {
    /// What it is the heading of, if it is one.
    heads: Option<TableHeaderScope>,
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
    let mut page = Composing::new(fonts, scale);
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
    if let Some((replaced, day)) = report.replaces.zip(request.replaced_on.as_deref()) {
        let said = (strings.replaces.replace("{number}", &grouped(replaced))).replace("{day}", day);
        page.text(Role::Paragraph, &said, BODY);
    }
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
                    request.label_of(outcome),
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
            strings.kept.to_owned(),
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

impl<'a> Composing<'a> {
    const fn new(fonts: &'a ReportFonts, scale: f32) -> Self {
        Self {
            fonts,
            scale,
            top: MARGIN,
            blocks: Vec::new(),
        }
    }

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
    /// language nobody stated. The values stand beside the widest label.
    fn table(&mut self, rows: Vec<(&str, String, bool, bool)>) {
        let size = BODY * self.scale;
        let labels = rows
            .iter()
            .flat_map(|(label, ..)| self.fonts.wrapped(label, size, MAX_LABELS));
        let widest = labels.map(|line| line.width()).fold(MIN_LABELS, f32::max);
        let values = (MARGIN + widest + GAP, CONTENT_WIDTH - widest - GAP);
        let rows = rows
            .into_iter()
            .map(|(label, value, is_label_written, is_value_written)| {
                let labels = (MARGIN, MAX_LABELS);
                let label = (labels, Some(TableHeaderScope::Row), label, is_label_written);
                self.row(BODY, [label, (values, None, &value, is_value_written)])
            })
            .collect();
        self.top += GAP * self.scale;
        self.blocks.push(Block::Table(rows));
    }

    /// The row of `cells`, each its column, what it is the heading of, its text,
    /// and whether the language of that is unknown.
    fn row<const COLUMNS: usize>(
        &mut self,
        size: f32,
        cells: [(Column, Option<TableHeaderScope>, &str, bool); COLUMNS],
    ) -> Vec<Cell> {
        let mut deepest = 0.0_f32;
        let row = cells.map(|((x, within), heads, text, is_unknown_language)| {
            let (lines, depth) = self.set(text, size, (x, self.top), within);
            deepest = deepest.max(depth);
            Cell {
                heads,
                is_unknown_language,
                lines,
            }
        });
        self.top += deepest + 4.0 * self.scale;
        row.into()
    }

    /// The QR code of `held`, at the error correction level M
    /// (`specs/platform/score-reports` "QR code of a report"), described by
    /// `alt`, with a paragraph of each of `beside` at its right.
    fn figure(&mut self, alt: &str, held: &str, beside: &[String]) {
        let code = QrCode::with_error_correction_level(held, EcLevel::M)
            .expect("a QR code at the level M holds the 2,331 bytes a report gives it at most");
        self.blocks.push(Block::Figure {
            alt: alt.to_owned(),
            top: self.top,
            code,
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

/// The lines of text of `block`.
fn lines_of(block: &Block) -> Vec<&Placed> {
    match block {
        Block::Text(_, lines) => lines.iter().collect(),
        Block::Table(rows) => {
            let cells = rows.iter().flatten();
            cells.flat_map(|cell| &cell.lines).collect()
        }
        Block::Figure { .. } => Vec::new(),
    }
}

/// How far down the page `blocks` reach, in points.
fn bottom(blocks: &[Block]) -> f32 {
    let lines = blocks.iter().flat_map(lines_of);
    let ends = lines.map(|placed| placed.baseline + placed.size * (LEADING - 1.0));
    let figures = blocks.iter().filter_map(|block| match block {
        Block::Figure { top, .. } => Some(top + QR_SIDE),
        _ => None,
    });
    ends.chain(figures).fold(0.0, f32::max)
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
            for row in rows {
                let mut cells = TagGroup::new(Tag::TR);
                for cell in row {
                    // The empty language, of text whose language nobody stated
                    // (14.9.2.2).
                    let language = cell.is_unknown_language.then(String::new);
                    let tag = match cell.heads {
                        Some(scope) => Tag::TH(scope).with_lang(language).into(),
                        None => Tag::TD.with_lang(language).into(),
                    };
                    cells.push(with_children(tag, draw_lines(surface, fonts, &cell.lines)));
                }
                table.push(cells);
            }
            table
        }
        Block::Figure { alt, top, code } => {
            let identifier = surface.start_tagged(ContentTag::Other);
            draw_code(surface, code, *top);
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

/// Draws `code` in a square of [`QR_SIDE`] whose top left corner is at the
/// margin and `top`, its quiet zone within it. Each run of dark modules in a
/// row is a stroke as wide as a module, and the unit is a module, counted
/// from the middle of the first row, so that each coordinate is a whole
/// number: as rectangles in points, the code took most of the document's
/// bytes.
#[expect(
    clippy::cast_precision_loss,
    reason = "a QR code has at most 177 modules a side"
)]
fn draw_code(surface: &mut Surface<'_>, code: &QrCode, top: f32) {
    let module = QR_SIDE / (code.width() + 2 * QUIET_ZONE) as f32;
    let edge = QUIET_ZONE as f32 * module;
    let mut path = PathBuilder::new();
    for (row, modules) in code.to_colors().chunks(code.width()).enumerate() {
        let mut start = 0;
        for run in modules.chunk_by(|one, next| one == next) {
            let end = start + run.len();
            if run[0] == Color::Dark {
                path.move_to(start as f32, row as f32);
                path.line_to(end as f32, row as f32);
            }
            start = end;
        }
    }
    surface.push_transform(&Transform::from_row(
        module,
        0.0,
        0.0,
        module,
        MARGIN + edge,
        top + edge + module / 2.0,
    ));
    surface.set_fill(None);
    surface.set_stroke(Some(Stroke::default()));
    if let Some(path) = path.finish() {
        surface.draw_path(&path);
    }
    surface.set_stroke(None);
    surface.pop();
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
