//! The pages that list, before the reports of an examination or of one of its
//! rooms, each candidate who has none, with the reason
//! (`specs/platform/score-reports` "Candidates without a report listed").

use krilla::tagging::TableHeaderScope;

use super::strings::{self, Words};
use super::{
    Block, CONTENT_WIDTH, Column, Composing, DocumentRequest, GAP, HEADING, MARGIN, NotDrawn,
    PAGE_HEIGHT, ReportFonts, Role, SMALL, title_of_all, written,
};

/// More rows than a page holds, each of one line.
pub(crate) const MOST_ROWS: usize = 48;

/// The columns of the entry number, the name, the reference, and the reason.
const COLUMNS: [Column; 4] = [
    (MARGIN, 78.0 - GAP),
    (MARGIN + 78.0, 150.0 - GAP),
    (MARGIN + 228.0, 104.0 - GAP),
    (MARGIN + 332.0, CONTENT_WIDTH - 332.0),
];

/// A candidate who has no report.
#[derive(Debug, Clone)]
pub(crate) struct Missing {
    pub(crate) number: i32,
    pub(crate) name: String,
    pub(crate) reference: String,
    pub(crate) reason: Reason,
}

/// Why an entry has no issued report: the first of these that holds of it, or
/// of its last attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum Reason {
    Withdrawn,
    NoAttempt,
    InProgress,
    Terminated,
    Cancelled,
    NotFinal,
    NotReleased,
    /// The queue issues it within seconds.
    NotIssued,
    /// The queue has looked, and issued none.
    NoScore,
    /// It is issued, and holds letters that none of the fonts has.
    NotPrintable,
}

impl Reason {
    /// The reason in `words`.
    const fn said(self, words: &Words) -> &'static str {
        match self {
            Self::Withdrawn => words.withdrawn,
            Self::NoAttempt => words.no_attempt,
            Self::InProgress => words.in_progress,
            Self::Terminated => words.terminated,
            Self::Cancelled => words.cancelled,
            Self::NotFinal => words.not_final,
            Self::NotReleased => words.not_released,
            Self::NotIssued => words.not_issued,
            Self::NoScore => words.no_score,
            Self::NotPrintable => words.not_printable,
        }
    }
}

/// The PDF document of the page that lists the first of `missing`, of the
/// examination of a title or of a room of it, and how many it lists: as many
/// as it holds, and one at the least. A dash stands in the place of a text that
/// the fonts lack a letter of.
///
/// # Errors
///
/// As [`super::render`].
pub(crate) fn render_missing(
    fonts: &ReportFonts,
    request: &DocumentRequest,
    (examination, room): (&str, Option<&str>),
    missing: &[Missing],
) -> Result<(Vec<u8>, usize), NotDrawn> {
    let words = strings::of(request.language);
    let printed = |text: &str| if fonts.print(text) { text } else { "–" }.to_owned();
    let mut page = Composing::new(fonts, 1.0);
    let heading = Role::Heading(1, words.missing.to_owned());
    page.text(heading, words.missing, HEADING);
    let mut of = vec![(words.examination, printed(examination), false, true)];
    of.extend(room.map(|room| (words.room, printed(room), false, true)));
    page.table(of);
    let [number, name, reference, reason] = COLUMNS;
    let head = |column, text| (column, Some(TableHeaderScope::Column), text, false);
    let mut rows = vec![page.row(
        SMALL,
        [
            head(number, words.entry_number),
            head(name, words.name),
            head(reference, words.reference),
            head(reason, words.reason),
        ],
    )];
    for one in missing {
        let row = page.row(
            SMALL,
            [
                (number, None, &one.number.to_string(), false),
                (name, None, &printed(&one.name), true),
                (reference, None, &printed(&one.reference), true),
                (reason, None, one.reason.said(words), false),
            ],
        );
        if page.top > PAGE_HEIGHT - MARGIN && rows.len() > 1 {
            break;
        }
        rows.push(row);
    }
    let listed = rows.len() - 1;
    page.blocks.push(Block::Table(rows));
    let title = title_of_all(words, examination);
    let document = written(fonts, &page.blocks, title, request.language.name())?;
    Ok((document, listed))
}
