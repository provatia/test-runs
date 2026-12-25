//! Where the parts of a document stand, as lines and columns.

use crate::diagnostics::Position;

/// Converts byte offsets to one-based lines and columns, counting columns in
/// characters.
pub(super) struct LineIndex<'a> {
    text: &'a str,
    starts: Vec<usize>,
    /// The offset located last and its position. Offsets mostly grow, so a
    /// column is counted on from there rather than from the start of its
    /// line, which keeps locating every event of a long line linear in its
    /// length.
    last: (usize, Position),
}

impl<'a> LineIndex<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(index, _)| index + 1))
            .collect();
        Self {
            text,
            starts,
            last: (0, Position::new(1, 1)),
        }
    }

    /// The position of the character holding the byte at `offset`; an
    /// offset quick-xml reports may fall inside a character.
    pub(super) fn position(&mut self, offset: u64) -> Position {
        let mut offset = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.starts.partition_point(|start| *start <= offset) - 1;
        let (last_offset, last_position) = self.last;
        let (from, column) = if last_position.line() == line + 1 && last_offset <= offset {
            (last_offset, last_position.column())
        } else {
            (self.starts[line], 1)
        };
        let position = Position::new(line + 1, column + self.text[from..offset].chars().count());
        self.last = (offset, position);
        position
    }
}

/// The position reached by reading `text` from `from`.
pub(super) fn advanced(from: Position, text: &str) -> Position {
    text.chars().fold(from, |position, character| {
        if character == '\n' {
            Position::new(position.line() + 1, 1)
        } else {
            Position::new(position.line(), position.column() + 1)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_on_one_line_are_counted_on_from_the_last() {
        let mut lines = LineIndex::new("<a>é<b/>\n<c/>é<d/></a>");
        assert_eq!(lines.position(5), Position::new(1, 5));
        assert_eq!(lines.position(9), Position::new(1, 9));
        assert_eq!(lines.position(14), Position::new(2, 5));
        assert_eq!(lines.position(17), Position::new(2, 7));
        assert_eq!(
            lines.position(1),
            Position::new(1, 2),
            "an earlier offset is counted from its line's start"
        );
    }

    #[test]
    fn an_offset_inside_a_character_is_located_at_that_character() {
        let mut lines = LineIndex::new("<a>\né</a>");
        assert_eq!(lines.position(5), Position::new(2, 1));
        assert_eq!(lines.position(6), Position::new(2, 2));
    }
}
