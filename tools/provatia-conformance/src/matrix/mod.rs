//! The coverage matrix: one entry for every element the QTI 3.0.1 XSD
//! declares and for every attribute of each, with the fixtures that exercise
//! it or the reason it has no behaviour of its own. `derive` builds its
//! entries from the XSD.
//!
//! The matrix is stored as tab-separated values with the columns `element`,
//! `attribute` (empty for an element's own entry), `fixtures`, separated by
//! spaces, and `reason`.

pub(crate) mod coverage;
pub(crate) mod derive;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use crate::Result;
use crate::fixtures::FixtureId;

/// The header row of the tab-separated form.
const HEADER: &str = "element\tattribute\tfixtures\treason";

/// An element, or an attribute of an element.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Key {
    pub(crate) element: String,
    pub(crate) attribute: Option<String>,
}

impl Key {
    pub(crate) fn new(element: &str, attribute: Option<&str>) -> Self {
        Self {
            element: element.to_owned(),
            attribute: attribute.map(str::to_owned),
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.attribute {
            Some(attribute) => write!(f, "{}/@{attribute}", self.element),
            None => f.write_str(&self.element),
        }
    }
}

impl FromStr for Key {
    type Err = String;

    /// Reads `element` or `element/@attribute`.
    fn from_str(text: &str) -> std::result::Result<Self, String> {
        let (element, attribute) = match text.split_once("/@") {
            Some((element, attribute)) => (element, Some(attribute)),
            None => (text, None),
        };
        if element.is_empty() || attribute.is_some_and(str::is_empty) {
            return Err(format!(
                "\"{text}\" is not an element or element/@attribute"
            ));
        }
        Ok(Key::new(element, attribute))
    }
}

/// What is recorded about one element or attribute.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) fixtures: Vec<FixtureId>,
    pub(crate) reason: String,
}

/// The matrix, ordered by element and then attribute, with each element's
/// own entry before its attributes.
pub(crate) type Matrix = BTreeMap<Key, Entry>;

/// Carries the fixtures and reasons recorded in `existing` over to the
/// entries of `generated` with the same key. Entries of `existing` that the
/// schema no longer declares are dropped, and the keys of those that
/// recorded fixtures or a reason are returned, so that the loss is shown.
pub(crate) fn merge(mut generated: Matrix, existing: &Matrix) -> (Matrix, Vec<Key>) {
    for (key, entry) in &mut generated {
        if let Some(recorded) = existing.get(key) {
            entry.fixtures.clone_from(&recorded.fixtures);
            entry.reason.clone_from(&recorded.reason);
        }
    }
    let dropped = existing
        .iter()
        .filter(|(key, entry)| {
            !generated.contains_key(*key)
                && (!entry.fixtures.is_empty() || !entry.reason.is_empty())
        })
        .map(|(key, _)| key.clone())
        .collect();
    (generated, dropped)
}

/// Adds `fixture` to the fixtures of each entry in `keys`. Fails, changing
/// nothing, if an entry is not in the matrix.
pub(crate) fn register(matrix: &mut Matrix, fixture: &FixtureId, keys: &[Key]) -> Result<()> {
    let unknown: Vec<_> = keys
        .iter()
        .filter(|key| !matrix.contains_key(key))
        .map(ToString::to_string)
        .collect();
    if !unknown.is_empty() {
        return Err(format!("not in the coverage matrix: {}", unknown.join(", ")).into());
    }
    for (_, entry) in matrix.iter_mut().filter(|(key, _)| keys.contains(key)) {
        if !entry.fixtures.iter().any(|existing| existing == fixture) {
            entry.fixtures.push(fixture.clone());
            entry.fixtures.sort();
        }
    }
    Ok(())
}

/// Each fixture the matrix names that is not among `known`, as a problem.
pub(crate) fn unknown_fixtures(matrix: &Matrix, known: &BTreeSet<FixtureId>) -> Vec<String> {
    let named: BTreeSet<&FixtureId> = matrix.values().flat_map(|entry| &entry.fixtures).collect();
    named
        .into_iter()
        .filter(|fixture| !known.contains(*fixture))
        .map(|fixture| format!("the coverage matrix names {fixture}, which is not a fixture"))
        .collect()
}

/// Writes a matrix in its tab-separated form.
pub(crate) fn to_tsv(matrix: &Matrix) -> String {
    let rows = matrix.iter().map(|(key, entry)| {
        format!(
            "{}\t{}\t{}\t{}",
            key.element,
            key.attribute.as_deref().unwrap_or(""),
            entry
                .fixtures
                .iter()
                .map(FixtureId::as_str)
                .collect::<Vec<_>>()
                .join(" "),
            entry.reason,
        )
    });
    std::iter::once(HEADER.to_owned())
        .chain(rows)
        .map(|line| line + "\n")
        .collect()
}

/// Reads a matrix from its tab-separated form.
pub(crate) fn from_tsv(text: &str) -> Result<Matrix> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, HEADER)) => {}
        _ => return Err(format!("the first line must be the header {HEADER:?}").into()),
    }
    let mut matrix = Matrix::new();
    for (index, line) in lines {
        let line_number = index + 1;
        let fields: Vec<_> = line.split('\t').collect();
        let [element, attribute, fixtures, reason] = fields[..] else {
            return Err(format!(
                "line {line_number}: expected 4 fields, found {}",
                fields.len()
            )
            .into());
        };
        let key = Key::new(element, (!attribute.is_empty()).then_some(attribute));
        let entry = Entry {
            fixtures: fixtures.split_whitespace().map(FixtureId::new).collect(),
            reason: reason.to_owned(),
        };
        if matrix.insert(key, entry).is_some() {
            return Err(format!("line {line_number}: duplicate entry").into());
        }
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matrix of the element `p`, its attribute `class`, and `qti-x`,
    /// with no fixtures or reasons.
    fn matrix() -> Matrix {
        [
            Key::new("p", None),
            Key::new("p", Some("class")),
            Key::new("qti-x", None),
        ]
        .into_iter()
        .map(|key| (key, Entry::default()))
        .collect()
    }

    #[test]
    fn tsv_round_trip_and_merge_keep_fixtures_and_reasons() {
        let generated = matrix();
        let mut recorded = generated.clone();
        recorded
            .get_mut(&Key::new("p", None))
            .expect("the matrix has the entry")
            .fixtures = vec![FixtureId::new("rendering/choice/max-choices")];
        let reread = from_tsv(&to_tsv(&recorded)).expect("the matrix reads back");
        assert_eq!(reread, recorded);
        assert_eq!(
            merge(generated.clone(), &reread),
            (recorded.clone(), Vec::new())
        );
        let mut undeclared = reread;
        undeclared.insert(
            Key::new("p", Some("gone")),
            Entry {
                reason: "Passed to the browser as written.".to_owned(),
                ..Entry::default()
            },
        );
        assert_eq!(
            merge(generated, &undeclared),
            (recorded, vec![Key::new("p", Some("gone"))]),
            "an entry the schema no longer declares is named with what it recorded"
        );
    }

    #[test]
    fn register_adds_a_fixture_once_and_rejects_unknown_entries() {
        let mut matrix = matrix();
        let keys: Vec<Key> = ["p", "p/@class"]
            .iter()
            .map(|key| key.parse().expect("the key is an entry"))
            .collect();
        let (a, b) = (FixtureId::new("runtime/a"), FixtureId::new("runtime/b"));
        register(&mut matrix, &b, &keys).expect("the fixture is registered");
        register(&mut matrix, &a, &keys).expect("the fixture is registered");
        register(&mut matrix, &a, &keys).expect("the fixture is registered");
        assert_eq!(matrix[&keys[1]].fixtures, [a, b]);

        let before = matrix.clone();
        let error = register(
            &mut matrix,
            &FixtureId::new("runtime/c"),
            &[
                "p".parse().expect("the key is an entry"),
                "q/@x".parse().expect("the key is an entry"),
            ],
        );
        assert_eq!(
            error
                .expect_err("a key outside the matrix is an error")
                .to_string(),
            "not in the coverage matrix: q/@x"
        );
        assert_eq!(matrix, before);
        assert_eq!(
            "p/@".parse::<Key>(),
            Err(r#""p/@" is not an element or element/@attribute"#.to_owned())
        );

        let known: BTreeSet<FixtureId> = [FixtureId::new("runtime/a")].into();
        assert_eq!(
            unknown_fixtures(&matrix, &known),
            ["the coverage matrix names runtime/b, which is not a fixture"]
        );
    }
}
