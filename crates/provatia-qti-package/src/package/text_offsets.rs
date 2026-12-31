//! Where a text holds what the tree read from it gives a position.

use std::iter;

use provatia_qti::Position;

/// The offset at which each line of a text begins, by which the position of
/// a node of its tree is found in it.
pub(super) struct TextOffsets<'t> {
    text: &'t str,
    lines: Vec<usize>,
}

impl<'t> TextOffsets<'t> {
    pub(super) fn new(text: &'t str) -> Self {
        // Positions count no byte order mark.
        let first = if text.starts_with('\u{FEFF}') { 3 } else { 0 };
        let next = text.match_indices('\n').map(|(at, _)| at + 1);
        Self {
            text,
            lines: iter::once(first).chain(next).collect(),
        }
    }

    /// The offset of the character at `position`, if the text holds one.
    pub(super) fn of(&self, position: Position) -> Option<usize> {
        let line = *self.lines.get(position.line().checked_sub(1)?)?;
        let (column, _) = self.text[line..]
            .char_indices()
            .nth(position.column().checked_sub(1)?)?;
        Some(line + column)
    }
}
