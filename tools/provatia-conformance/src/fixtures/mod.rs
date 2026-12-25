//! Fixtures: finding them under `conformance/fixtures/`, and the checks of
//! their provenance, of their format, and of the features they list.

pub(crate) mod features;
pub(crate) mod provenance;
pub(crate) mod schema;

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Result, files};

/// The file that defines a fixture. The fixture's identifier is the path of
/// its directory relative to the fixtures root.
const FIXTURE_FILE: &str = "fixture.json";

/// A fixture file and its parsed contents.
#[derive(Debug, Clone)]
pub(crate) struct Fixture {
    pub(crate) id: FixtureId,
    /// The directory holding the fixture file and the documents it names.
    pub(crate) directory: PathBuf,
    pub(crate) document: Value,
}

impl Fixture {
    /// The feature identifiers of the Conformance Certification Guide that
    /// the fixture lists in `features`, in its order.
    pub(crate) fn features(&self) -> Vec<String> {
        self.strings("features")
    }

    /// The identifiers of the interpretation record's entries that the
    /// fixture lists in `interpretations`, in its order.
    pub(crate) fn interpretations(&self) -> Vec<String> {
        self.strings("interpretations")
    }

    /// Whether the fixture expects the creation of its session to be
    /// rejected, its session's `expect` being `{"rejected": true}`.
    pub(crate) fn rejects_session(&self) -> bool {
        self.document
            .pointer("/session/expect/rejected")
            .is_some_and(|rejected| rejected == true)
    }

    /// The XML documents of the fixture.
    pub(crate) fn documents(&self) -> Result<Vec<PathBuf>> {
        files::files(&self.directory, &|path| {
            path.extension().is_some_and(|extension| extension == "xml")
        })
    }

    /// A problem for each XML document of the fixture that neither its file
    /// nor another of its documents names: an implementation never reads it,
    /// so what it holds is shown by nothing. A package names its documents
    /// in its manifest, or leaves one out on purpose.
    pub(crate) fn unnamed_documents(&self) -> Result<Vec<String>> {
        if self.id.kind() == "package" {
            return Ok(Vec::new());
        }
        let mut texts = vec![(PathBuf::new(), self.document.to_string())];
        for path in self.documents()? {
            let text = crate::read(&path)?;
            texts.push((path, text));
        }
        Ok(texts[1..]
            .iter()
            .filter_map(|(path, _)| Some((path, path.file_name()?.to_str()?)))
            .filter(|(path, name)| {
                !texts
                    .iter()
                    .any(|(other, text)| other != *path && text.contains(name))
            })
            .map(|(_, name)| format!("{}: names {name} nowhere", self.id))
            .collect())
    }

    /// The strings of the array `member` of the fixture file, which the
    /// format check requires to hold only strings.
    fn strings(&self, member: &str) -> Vec<String> {
        self.document
            .get(member)
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }
}

/// The identifier of a fixture: the path of its directory relative to the
/// fixtures root, with `/` separators, such as `runtime/choice/match-correct`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FixtureId(String);

impl FixtureId {
    pub(crate) fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The kind of the fixture, the first component of its identifier, such
    /// as `runtime`.
    pub(crate) fn kind(&self) -> &str {
        self.0.split('/').next().unwrap_or_default()
    }
}

impl fmt::Display for FixtureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Every fixture under `root`, in order of identifier.
pub(crate) fn discover(root: &Path) -> Result<Vec<Fixture>> {
    if !root.is_dir() {
        return Err(format!("{} is not a directory of fixtures", root.display()).into());
    }
    let paths = files::files(root, &|path| {
        path.file_name().is_some_and(|name| name == FIXTURE_FILE)
    })?;
    let stray = files::files(root, &|path| {
        path.extension().is_some_and(|extension| extension == "xml")
            && !path
                .ancestors()
                .any(|directory| directory.join(FIXTURE_FILE).is_file())
    })?;
    if let Some(document) = stray.first() {
        return Err(format!("{} belongs to no fixture", document.display()).into());
    }
    paths
        .into_iter()
        .map(|path| {
            let directory = path.parent().ok_or("fixture file without a directory")?;
            let id = directory
                .strip_prefix(root)?
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let document = serde_json::from_str(&crate::read(&path)?)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            Ok(Fixture {
                id: FixtureId::new(id),
                directory: directory.to_path_buf(),
                document,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_material::Scratch;

    #[test]
    fn discover_derives_identifiers_from_directories() {
        let root = Scratch::new();
        root.write("runtime/choice/fixture.json", "{}");
        root.write("runtime/choice/item.xml", "<x/>");
        let fixtures = discover(root.path()).expect("the fixtures are found");
        let ids: Vec<_> = fixtures.iter().map(|fixture| fixture.id.as_str()).collect();
        assert_eq!(ids, ["runtime/choice"]);
    }

    /// qti/conformance-suite#Document that its fixture names nowhere
    #[test]
    fn a_document_that_the_fixture_names_nowhere_is_a_problem() {
        let root = Scratch::new();
        root.write(
            "runtime/choice/fixture.json",
            r#"{ "subject": { "test": "test.xml" } }"#,
        );
        root.write("runtime/choice/test.xml", r#"<x href="items/item.xml"/>"#);
        root.write("runtime/choice/items/item.xml", "<x/>");
        root.write("runtime/choice/left.xml", r#"<x href="left.xml"/>"#);
        let fixtures = discover(root.path()).expect("the fixtures are found");
        assert_eq!(
            fixtures[0].unnamed_documents().expect("they are read"),
            ["runtime/choice: names left.xml nowhere"]
        );
    }

    /// qti/conformance-suite#Document that its fixture names nowhere
    #[test]
    fn a_document_beside_no_fixture_file_is_an_error() {
        let root = Scratch::new();
        root.write("runtime/choice/fixture.jsn", "{}");
        root.write("runtime/choice/items/item.xml", "<x/>");
        let Err(error) = discover(root.path()) else {
            panic!("the document is refused");
        };
        assert_eq!(
            error.to_string(),
            format!(
                "{} belongs to no fixture",
                root.path().join("runtime/choice/items/item.xml").display()
            )
        );
    }

    #[test]
    fn a_missing_fixtures_directory_is_an_error() {
        let scratch = Scratch::new();
        let root = scratch.path().join("missing");
        assert_eq!(
            discover(&root)
                .expect_err("a missing directory is an error")
                .to_string(),
            format!("{} is not a directory of fixtures", root.display())
        );
    }
}
