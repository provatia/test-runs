//! The coverage check: every entry of the matrix names a fixture or a
//! reason, except the two constructs whose behaviour QTI leaves to a vendor.

use std::fmt;

use super::{Key, Matrix};

/// Elements whose behaviour QTI leaves to a vendor. They and their attributes
/// are excluded from the check.
const VENDOR_DEFINED: [&str; 2] = ["qti-custom-interaction", "qti-custom-operator"];

/// The state of the matrix as the check sees it.
pub(crate) struct Report<'a> {
    matrix: &'a Matrix,
    uncovered: Vec<&'a Key>,
}

impl<'a> Report<'a> {
    /// The report on the entries of `matrix`.
    pub(crate) fn new(matrix: &'a Matrix) -> Self {
        let uncovered = matrix
            .iter()
            .filter(|(key, entry)| {
                entry.fixtures.is_empty()
                    && entry.reason.is_empty()
                    && !VENDOR_DEFINED.contains(&key.element.as_str())
            })
            .map(|(key, _)| key)
            .collect();
        Self { matrix, uncovered }
    }

    /// Whether every entry checked is covered.
    pub(crate) fn passes(&self) -> bool {
        self.uncovered.is_empty()
    }
}

impl fmt::Display for Report<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let with_fixtures = self
            .matrix
            .values()
            .filter(|entry| !entry.fixtures.is_empty())
            .count();
        let with_reason = self
            .matrix
            .values()
            .filter(|entry| entry.fixtures.is_empty() && !entry.reason.is_empty())
            .count();
        let vendor_defined = self
            .matrix
            .keys()
            .filter(|key| VENDOR_DEFINED.contains(&key.element.as_str()))
            .count();

        writeln!(f, "Coverage matrix: {} entries", self.matrix.len())?;
        writeln!(f, "  with fixtures:                {with_fixtures}")?;
        writeln!(f, "  no behaviour of their own:    {with_reason}")?;
        writeln!(f, "  vendor-defined, not checked:  {vendor_defined}")?;
        writeln!(f, "  uncovered: {}", self.uncovered.len())?;
        if !self.uncovered.is_empty() {
            writeln!(f, "Uncovered entries:")?;
            for key in &self.uncovered {
                writeln!(f, "  {key}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::FixtureId;
    use crate::matrix::Entry;
    use crate::matrix::from_tsv;

    fn entry(fixtures: &[&str], reason: &str) -> Entry {
        Entry {
            fixtures: fixtures
                .iter()
                .map(|fixture| FixtureId::new(*fixture))
                .collect(),
            reason: reason.to_owned(),
        }
    }

    /// qti/conformance-suite#Element without a fixture
    #[test]
    fn element_without_fixture_or_reason_is_reported_by_name() {
        let matrix: Matrix = [
            (
                Key::new("qti-choice-interaction", None),
                entry(&["rendering/choice/max-choices"], ""),
            ),
            (Key::new("qti-prompt", None), entry(&[], "")),
            (
                Key::new("qti-stylesheet", Some("media")),
                entry(&[], "Passed to the browser as written."),
            ),
        ]
        .into();
        let report = Report::new(&matrix);
        assert!(!report.passes());
        let text = report.to_string();
        assert!(text.contains("uncovered: 1"), "{text}");
        assert!(
            text.contains("Uncovered entries:\n  qti-prompt\n"),
            "{text}"
        );
    }

    /// The committed matrix passes the check, and fails it, naming the
    /// entry, once an entry's fixtures are removed.
    #[test]
    fn the_committed_matrix_fails_once_an_entry_loses_its_fixtures() {
        let mut matrix = from_tsv(include_str!("../../../../conformance/coverage-matrix.tsv"))
            .expect("the committed matrix reads");
        let report = Report::new(&matrix);
        assert!(report.passes(), "{report}");
        let key = Key::new("qti-match-interaction", Some("max-associations"));
        matrix
            .get_mut(&key)
            .expect("the matrix holds max-associations of the match interaction")
            .fixtures
            .clear();
        let report = Report::new(&matrix);
        assert!(!report.passes());
        let text = report.to_string();
        assert!(
            text.contains("Uncovered entries:\n  qti-match-interaction/@max-associations\n"),
            "{text}"
        );
    }

    #[test]
    fn vendor_defined_constructs_are_not_checked() {
        let matrix: Matrix = [
            (Key::new("qti-custom-interaction", None), entry(&[], "")),
            (
                Key::new("qti-custom-operator", Some("class")),
                entry(&[], ""),
            ),
            (Key::new("qti-prompt", None), entry(&[], "")),
        ]
        .into();
        let report = Report::new(&matrix);
        assert_eq!(report.uncovered, [&Key::new("qti-prompt", None)]);
        let text = report.to_string();
        assert!(
            text.contains("  vendor-defined, not checked:  2\n"),
            "{text}"
        );
    }
}
