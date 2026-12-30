//! Diagnostics: why a document was rejected, and where.

use std::fmt;

use crate::capped_list::CappedList;
use crate::xml::Element;

/// The maximum number of violations a [`DocumentError`] reports; it counts
/// the rest, so that the report of a document with a violation in each of
/// its many elements stays short.
pub const MAX_DIAGNOSTICS_REPORTED: usize = 100;

/// The bytes of a value of a document that a diagnostic quotes, the longest
/// path in a package, so that a value that may name a file is quoted whole.
pub const MAX_QUOTED_BYTES: usize = 1_024;

/// `value`, a value of a document that a diagnostic quotes, cut to its first
/// [`MAX_QUOTED_BYTES`] bytes and marked `…` ("Values quoted in a
/// diagnostic", `qti/content-model`), so that the report of a document whose
/// values are megabytes long stays small.
///
/// ```
/// use provatia_qti::{MAX_QUOTED_BYTES, excerpt};
///
/// assert_eq!(excerpt("Mars"), "Mars");
/// let quoted = excerpt(&"é".repeat(MAX_QUOTED_BYTES));
/// assert_eq!(quoted, format!("{}…", "é".repeat(MAX_QUOTED_BYTES / 2)));
/// ```
#[must_use]
pub fn excerpt(value: &str) -> String {
    if value.len() <= MAX_QUOTED_BYTES {
        return value.to_owned();
    }
    format!("{}…", &value[..value.floor_char_boundary(MAX_QUOTED_BYTES)])
}

/// A place in a document: a one-based line and a one-based column counted in
/// characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    line: usize,
    column: usize,
}

impl Position {
    /// The position at `line` and `column`, both counted from 1.
    #[must_use]
    pub(crate) const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }

    /// The line, counted from 1.
    #[must_use]
    pub const fn line(self) -> usize {
        self.line
    }

    /// The column, counted from 1 in characters.
    #[must_use]
    pub const fn column(self) -> usize {
        self.column
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// One violation in a document: where it occurs and the constraint it
/// violates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    position: Position,
    message: String,
}

impl Diagnostic {
    /// A violation at `position` of the constraint `message` states.
    #[must_use]
    pub fn new(position: Position, message: impl Into<String>) -> Self {
        Self {
            position,
            message: message.into(),
        }
    }

    /// Where the violation occurs.
    #[must_use]
    pub const fn position(&self) -> Position {
        self.position
    }

    /// The constraint violated, stated for a reader of the document.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.position, self.message)
    }
}

/// Where a model node was read from, so that diagnostics found after reading
/// can be located. It takes no part in equality: a document and the same
/// document laid out differently read to equal models. A node built in code
/// has no location.
#[derive(Debug, Clone, Copy, Default)]
pub struct Location(Option<Position>);

impl Location {
    /// The location of a node built in code.
    pub const NOWHERE: Self = Self(None);

    pub(crate) fn of(element: &Element) -> Self {
        Self(Some(element.position))
    }

    /// The position the node was read from, or `None` for a node built in
    /// code.
    #[must_use]
    pub fn position(self) -> Option<Position> {
        self.0
    }
}

impl PartialEq for Location {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Location {}

/// Why a document was rejected: the first [`MAX_DIAGNOSTICS_REPORTED`]
/// violations found in it, in document order, and the number of the others.
/// Each is of XML, of the XSD of the document, or of a rule that the
/// information model states beyond it, by which a document that the XSD finds
/// valid is rejected, as one that names a variable it does not declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentError {
    diagnostics: CappedList<Diagnostic>,
}

impl DocumentError {
    /// The error of the violations found in one document, put in document
    /// order. The first [`MAX_DIAGNOSTICS_REPORTED`] are kept and the others
    /// counted, whatever the limit of `diagnostics`.
    ///
    /// ```
    /// use provatia_qti::{CappedList, Diagnostic, DocumentError, MAX_DIAGNOSTICS_REPORTED, xml};
    ///
    /// let root = xml::parse("<a>\n  <b/>\n</a>")?;
    /// let b = root.elements().next().expect("a holds b");
    /// let mut diagnostics = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
    /// diagnostics.push(Diagnostic::new(b.position, "second"));
    /// diagnostics.push(Diagnostic::new(root.position, "first"));
    /// assert_eq!(DocumentError::new(diagnostics).to_string(), "1:1: first\n2:3: second");
    /// # Ok::<(), DocumentError>(())
    /// ```
    #[must_use]
    pub fn new(mut diagnostics: CappedList<Diagnostic>) -> Self {
        diagnostics.sort_by_key(Diagnostic::position);
        let mut capped = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
        capped.append(diagnostics);
        Self {
            diagnostics: capped,
        }
    }

    /// The violations reported, in document order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        self.diagnostics.kept()
    }

    /// The number of violations found beyond those reported.
    #[must_use]
    pub fn omitted(&self) -> usize {
        self.diagnostics.omitted()
    }

    /// The violations, those reported and those counted.
    #[must_use]
    pub fn into_list(self) -> CappedList<Diagnostic> {
        self.diagnostics
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.diagnostics.write(f, "violation")
    }
}

impl std::error::Error for DocumentError {}

impl IntoIterator for DocumentError {
    type Item = Diagnostic;
    type IntoIter = std::vec::IntoIter<Diagnostic>;

    /// The violations reported.
    fn into_iter(self) -> Self::IntoIter {
        self.diagnostics.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_keeps_the_first_violations_whatever_the_limit_it_is_given() {
        let found = MAX_DIAGNOSTICS_REPORTED * 2;
        let mut diagnostics = CappedList::new(found);
        for line in (1..=found).rev() {
            diagnostics.push(Diagnostic::new(Position::new(line, 1), "violation"));
        }
        let error = DocumentError::new(diagnostics);
        assert_eq!(error.diagnostics().len(), MAX_DIAGNOSTICS_REPORTED);
        assert_eq!(error.omitted(), found - MAX_DIAGNOSTICS_REPORTED);
        assert_eq!(error.diagnostics()[0].position(), Position::new(1, 1));
    }
}
