//! Fixtures: finding them under `conformance/fixtures/`, and the checks of
//! their provenance, of their format, and of the features they list.

pub(crate) mod features;
pub(crate) mod provenance;
pub(crate) mod schema;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use provatia_qti::xml::{self, Element};
use serde_json::Value;

use crate::{Result, files};

/// The file that defines a fixture. The fixture's identifier is the path of
/// its directory relative to the fixtures root.
const FIXTURE_FILE: &str = "fixture.json";

/// The interactions that hold no prompt: those within a line of text, the one
/// that ends an attempt, that whose objects stand on a stage, and that whose
/// module shows what it needs.
const WITHOUT_PROMPT: [&str; 5] = [
    "qti-end-attempt-interaction",
    "qti-inline-choice-interaction",
    "qti-portable-custom-interaction",
    "qti-position-object-interaction",
    "qti-text-entry-interaction",
];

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

    /// A problem for each XML document of the fixture that is not the
    /// [`subject`] of a session and that neither its file nor another of its
    /// documents names: an implementation never reads it, so what it holds is
    /// shown by nothing. A package names its documents in its manifest, or
    /// leaves one out on purpose.
    pub(crate) fn unnamed_documents(&self) -> Result<Vec<String>> {
        if self.id.kind() == "package" {
            return Ok(Vec::new());
        }
        let opened = match self.id.kind() {
            "runtime" => subject(&self.directory),
            _ => Vec::new(),
        };
        let mut texts = vec![(PathBuf::new(), self.document.to_string())];
        for path in self.documents()? {
            let text = crate::read(&path)?;
            texts.push((path, text));
        }
        Ok(texts[1..]
            .iter()
            .filter_map(|(path, _)| Some((path, path.file_name()?.to_str()?)))
            .filter(|(path, name)| {
                !opened.iter().any(|(_, opened)| opened == *path)
                    && !texts
                        .iter()
                        .any(|(other, text)| other != *path && names(text, name))
            })
            .map(|(_, name)| format!("{}: names {name} nowhere", self.id))
            .collect())
    }

    /// A problem for each interaction of a runtime fixture's items that no
    /// prompt explains, and for each hotspot without a label, its text
    /// alternative: neither a reader nor a candidate knows what it is for. A
    /// rendering fixture may show what a player does without them.
    pub(crate) fn unworded(&self) -> Result<Vec<String>> {
        let mut problems = Vec::new();
        if self.id.kind() != "runtime" {
            return Ok(problems);
        }
        for path in self.documents()? {
            // The check of the fixture's features reports a document that must
            // read and does not.
            if let Ok(root) = xml::parse(&crate::read(&path)?) {
                unworded(&root, &mut problems);
            }
        }
        Ok(problems
            .into_iter()
            .map(|problem| format!("{}: {problem}", self.id))
            .collect())
    }

    /// A problem for each text that a rendering fixture expects not to be
    /// shown or read aloud and none of its documents holds: it would pass
    /// whatever a player does.
    pub(crate) fn unwritten(&self) -> Result<Vec<String>> {
        let expected = |member| {
            self.document["expect"][member]
                .as_array()
                .into_iter()
                .flatten()
        };
        let mut texts: Vec<_> = expected("hidden")
            .filter_map(|observation| observation["text"].as_str())
            .chain(expected("unspoken").filter_map(Value::as_str))
            .collect();
        for path in self.documents()? {
            let document = crate::read(&path)?;
            texts.retain(|text| !document.contains(text));
        }
        Ok(texts
            .into_iter()
            .map(|text| format!("{}: none of its documents holds \"{text}\"", self.id))
            .collect())
    }

    /// The strings of the array `member` of the fixture file.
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

/// What the session of a runtime fixture in `directory` is of, the document
/// that declares its variables first: the test `test.xml`, with the PNP
/// document `pnp.xml` of its candidate where there is one, or, without a
/// test, the item `item.xml`.
pub(crate) fn subject(directory: &Path) -> Vec<(&'static str, PathBuf)> {
    let document = |kind| (kind, directory.join(kind).with_extension("xml"));
    let mut held = ["test", "pnp"].map(document).to_vec();
    held.retain(|(_, path)| path.is_file());
    if held.first().is_none_or(|(kind, _)| *kind != "test") {
        return vec![document("item")];
    }
    held
}

/// Whether `text` names the file `name`, and not one whose name ends in it.
fn names(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        !text[..at].ends_with(|it: char| it.is_alphanumeric() || matches!(it, '-' | '_' | '.'))
    })
}

/// Adds to `problems` what `element` and the elements in it lack, as
/// [`Fixture::unworded`] tells.
fn unworded(element: &Element, problems: &mut Vec<String>) {
    let name = element.name.local.as_str();
    let value = |attribute| {
        element
            .attribute(None, attribute)
            .map_or("", |it| it.value.as_str())
    };
    if name.ends_with("-interaction")
        && !WITHOUT_PROMPT.contains(&name)
        && !element.elements().any(|it| it.name.local == "qti-prompt")
    {
        problems.push(format!(
            "the {name} of {} has no prompt",
            value("response-identifier")
        ));
    }
    if ["qti-associable-hotspot", "qti-hotspot-choice"].contains(&name)
        && value("hotspot-label").is_empty()
    {
        problems.push(format!("the hotspot {} has no label", value("identifier")));
    }
    for child in element.elements() {
        unworded(child, problems);
    }
}

/// A problem for each item, test, and stimulus whose identifier another
/// fixture gives a document that differs: an implementation that holds the
/// whole suite at once would keep one of the two. Those of one fixture are
/// versions of one document, and a package is read by itself.
pub(crate) fn shared_identifiers(fixtures: &[Fixture]) -> Result<Vec<String>> {
    let mut held: BTreeMap<(String, String), (&FixtureId, Vec<String>)> = BTreeMap::new();
    let mut problems = Vec::new();
    for fixture in fixtures
        .iter()
        .filter(|fixture| fixture.id.kind() != "package")
    {
        for path in fixture.documents()? {
            let text = crate::read(&path)?;
            let Ok(root) = xml::parse(&text) else {
                continue;
            };
            let kind = root.name.local.clone();
            let Some(identifier) = root.attribute(None, "identifier") else {
                continue;
            };
            if !["item", "stimulus", "test"].contains(&kind.trim_start_matches("qti-assessment-")) {
                continue;
            }
            let (holder, versions) = held
                .entry((kind, identifier.value.clone()))
                .or_insert_with(|| (&fixture.id, Vec::new()));
            if *holder == &fixture.id {
                versions.push(text);
            } else if !versions.contains(&text) {
                problems.push(format!(
                    "{}: {} is the identifier of another document in {holder}",
                    fixture.id, identifier.value
                ));
            }
        }
    }
    Ok(problems)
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
            let document = crate::read_json(&path)?;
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

    /// qti/conformance-suite#Member written twice
    #[test]
    fn a_member_written_twice_is_an_error_that_names_the_file() {
        for (document, twice) in [
            (
                r#"{ "a": "b: \"c\": \\", "d": [{ "a": 1 }, { "a": 2 }] }"#,
                false,
            ),
            (r#"{ "a": 1, "b": { "c": 2, "c": 2 } }"#, true),
        ] {
            let root = Scratch::new();
            root.write("runtime/choice/fixture.json", document);
            let read = discover(root.path());
            let error = read.err().map(|error| error.to_string());
            assert_eq!(
                error.is_some_and(|error| {
                    error.ends_with("runtime/choice/fixture.json: an object holds a member twice")
                }),
                twice,
                "{document}"
            );
        }
    }

    /// qti/conformance-suite#Document that its fixture names nowhere
    #[test]
    fn a_document_that_the_fixture_names_nowhere_is_a_problem() {
        let root = Scratch::new();
        root.write("runtime/choice/fixture.json", "{}");
        root.write("runtime/choice/test.xml", r#"<x href="items/one.xml"/>"#);
        root.write("runtime/choice/pnp.xml", "<x/>");
        root.write("runtime/choice/items/one.xml", "<x/>");
        root.write("runtime/choice/item.xml", "<x/>");
        root.write("runtime/choice/left.xml", r#"<x href="left.xml"/>"#);
        root.write("runtime/choice/m.xml", "<x/>");
        let fixtures = discover(root.path()).expect("the fixtures are found");
        assert_eq!(
            fixtures[0].unnamed_documents().expect("they are read"),
            [
                "runtime/choice: names item.xml nowhere",
                "runtime/choice: names left.xml nowhere",
                "runtime/choice: names m.xml nowhere"
            ]
        );
    }

    /// qti/conformance-suite#Hotspot without a label
    #[test]
    fn an_interaction_without_a_prompt_and_a_hotspot_without_a_label_are_problems() {
        let item = r#"<body>
            <qti-hotspot-interaction response-identifier="AREA">
              <qti-prompt>Select Mars.</qti-prompt>
              <qti-hotspot-choice identifier="Mars" hotspot-label="Mars"/>
              <qti-hotspot-choice identifier="Venus"/>
            </qti-hotspot-interaction>
            <p><qti-text-entry-interaction response-identifier="WORD"/></p>
            <qti-choice-interaction response-identifier="CHOICE"/>
          </body>"#;
        let root = Scratch::new();
        for kind in ["rendering", "runtime"] {
            root.write(&format!("{kind}/areas/fixture.json"), "{}");
            root.write(&format!("{kind}/areas/item.xml"), item);
        }
        let fixtures = discover(root.path()).expect("the fixtures are found");
        let problems: Vec<_> = fixtures
            .iter()
            .flat_map(|fixture| fixture.unworded().expect("they are read"))
            .collect();
        assert_eq!(
            problems,
            [
                "runtime/areas: the hotspot Venus has no label",
                "runtime/areas: the qti-choice-interaction of CHOICE has no prompt",
            ]
        );
    }

    /// qti/conformance-suite#Hidden text that no document holds
    #[test]
    fn a_text_expected_not_to_show_stands_in_a_document() {
        let root = Scratch::new();
        root.write(
            "rendering/card/fixture.json",
            r#"{ "expect": {
                "hidden": [{ "text": "A moon" }, { "text": "A mon" }, { "role": "note" }],
                "unspoken": ["Io", "Jo"]
            } }"#,
        );
        root.write("rendering/card/item.xml", "<p>A moon</p>");
        root.write("rendering/card/passage.xml", "<p>Io</p>");
        let fixtures = discover(root.path()).expect("the fixtures are found");
        assert_eq!(
            fixtures[0].unwritten().expect("they are read"),
            [
                r#"rendering/card: none of its documents holds "A mon""#,
                r#"rendering/card: none of its documents holds "Jo""#
            ]
        );
    }

    /// qti/conformance-suite#Two items of one identifier
    #[test]
    fn an_identifier_belongs_to_one_document_of_the_suite() {
        let item = |identifier: &str, text: &str| {
            format!(
                r#"<qti-assessment-item identifier="{identifier}">{text}</qti-assessment-item>"#
            )
        };
        let root = Scratch::new();
        for (path, document) in [
            ("runtime/one/item.xml", item("mars", "Mars")),
            (
                "runtime/one/item-corrected.xml",
                item("mars", "The planet Mars"),
            ),
            ("runtime/three/item.xml", item("mars", "The god Mars")),
            (
                "runtime/three/part.xml",
                r#"<qti-assessment-section identifier="venus"/>"#.to_owned(),
            ),
            ("runtime/two/item.xml", item("mars", "Mars")),
            (
                "runtime/two/part.xml",
                r#"<qti-assessment-section identifier="venus" title=""/>"#.to_owned(),
            ),
        ] {
            root.write(path, &document);
        }
        root.write("package/mars/item.xml", &item("mars", "A bar of chocolate"));
        for fixture in [
            "package/mars",
            "runtime/one",
            "runtime/three",
            "runtime/two",
        ] {
            root.write(&format!("{fixture}/fixture.json"), "{}");
        }
        let fixtures = discover(root.path()).expect("the fixtures are found");
        assert_eq!(
            shared_identifiers(&fixtures).expect("they are read"),
            ["runtime/three: mars is the identifier of another document in runtime/one"]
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
