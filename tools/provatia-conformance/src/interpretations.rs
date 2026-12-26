//! The interpretation record check: the entries of
//! `conformance/interpretations.md`, a section each, are numbered in order;
//! a fixture, a source, and a document name only entries the record holds;
//! each entry is named by a fixture or a source; and a fixture whose item
//! depends on INT-016 names it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use provatia_qti::xml::{self, Element};

use crate::Result;
use crate::fixtures::Fixture;

/// The elements of the choices of an interaction.
const CHOICES: [&str; 9] = [
    "qti-associable-hotspot",
    "qti-gap",
    "qti-gap-img",
    "qti-gap-text",
    "qti-hotspot-choice",
    "qti-hottext",
    "qti-inline-choice",
    "qti-simple-associable-choice",
    "qti-simple-choice",
];

/// Each way the record `text` disagrees with `fixtures` and with the
/// sources and documents at `paths`, relative to `repository`: a path that
/// ends in `.md` is a document, and any other a source.
pub(crate) fn problems(
    text: &str,
    fixtures: &[Fixture],
    repository: &Path,
    paths: &[PathBuf],
) -> Result<Vec<String>> {
    let entries: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("## ")?.split_once(": "))
        .map(|(identifier, _)| identifier)
        .collect();
    let recorded: BTreeSet<&str> = entries.iter().copied().collect();
    let mut problems: Vec<String> = entries
        .windows(2)
        .filter(|pair| pair[1] <= pair[0])
        .map(|pair| format!("{}: follows {} in the record", pair[1], pair[0]))
        .collect();
    let mut relied_on = BTreeSet::new();
    let mut name = |place: &str, identifier: &str, relies: bool| {
        if !recorded.contains(identifier) {
            problems.push(format!(
                "{place}: names {identifier}, which the interpretation record does not hold"
            ));
        } else if relies {
            relied_on.insert(identifier.to_owned());
        }
    };
    for fixture in fixtures {
        for identifier in fixture.interpretations() {
            name(fixture.id.as_str(), &identifier, true);
        }
    }
    for path in paths {
        let source = path.extension().is_some_and(|extension| extension != "md");
        for identifier in named(&crate::read(&repository.join(path))?) {
            name(&path.to_string_lossy(), identifier, source);
        }
    }
    problems.extend(
        recorded
            .iter()
            .filter(|entry| !relied_on.contains(**entry))
            .map(|entry| format!("{entry}: no fixture, test, or source relies on it")),
    );
    Ok(problems)
}

/// A problem for each document of `fixture` in which choices of two
/// interactions have one identifier, unless the fixture names INT-016, by
/// which they may. An implementation that reads the information model
/// otherwise refuses the item, and its report would not say why.
pub(crate) fn shared_choices(fixture: &Fixture) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    if fixture.interpretations().contains(&"INT-016".to_owned()) {
        return Ok(problems);
    }
    for path in fixture.documents()? {
        // The check of the fixture's features reports one that must read and
        // does not.
        let Ok(root) = xml::parse(&crate::read(&path)?) else {
            continue;
        };
        if let Some(identifier) = shared_choice(&root, &mut BTreeSet::new()) {
            problems.push(format!(
                "{}: {} gives {identifier} to choices of two interactions, and the fixture does not name INT-016",
                fixture.id,
                path.strip_prefix(&fixture.directory)?.display()
            ));
        }
    }
    Ok(problems)
}

/// An identifier that a choice of an interaction in `element` has and
/// `taken`, the identifiers of the choices before the interaction, holds.
fn shared_choice<'a>(element: &'a Element, taken: &mut BTreeSet<&'a str>) -> Option<&'a str> {
    if !element.name.local.ends_with("-interaction") {
        return element
            .elements()
            .find_map(|child| shared_choice(child, taken));
    }
    let own = choices(element);
    let shared = own.intersection(taken).next().copied();
    taken.extend(own);
    shared
}

/// The identifiers of the choices in `element`.
fn choices(element: &Element) -> BTreeSet<&str> {
    element
        .elements()
        .flat_map(|child| {
            let own = child
                .attribute(None, "identifier")
                .filter(|_| CHOICES.contains(&child.name.local.as_str()));
            let mut found = choices(child);
            found.extend(own.map(|identifier| identifier.value.as_str()));
            found
        })
        .collect()
}

/// Each identifier of an entry that `text` names, `INT-` followed by
/// digits, in its order.
fn named(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("INT-").filter_map(|(start, prefix)| {
        let end = start + prefix.len();
        let digits = text[end..].bytes().take_while(u8::is_ascii_digit).count();
        (digits > 0).then(|| &text[start..end + digits])
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures::{self, FixtureId};
    use crate::test_material::Scratch;

    /// An identifier in two parts, since the check of the committed record
    /// reads those this file names.
    fn entry(number: &str) -> String {
        format!("INT-{number}")
    }

    #[test]
    fn the_record_holds_in_order_what_is_named_and_nothing_else() {
        let [one, two, three, four, five] = ["901", "902", "903", "904", "905"].map(entry);
        let workspace = Scratch::new();
        workspace.write(
            "src/orbits.rs",
            &format!("// As {two} reads, and {four}, where INT-NNN names none."),
        );
        workspace.write("docs/orbits.md", &format!("By {three}, and by {five}."));
        let fixture = Fixture {
            id: FixtureId::new("runtime/orbits"),
            directory: PathBuf::new(),
            document: json!({ "interpretations": [one, "INT-"] }),
        };
        let text: String = [&two, &one, &three]
            .map(|identifier| format!("## {identifier}: Orbits\n\n- **Reading:** Closed.\n\n"))
            .concat();
        assert_eq!(
            problems(
                &text,
                &[fixture],
                workspace.path(),
                &["docs/orbits.md", "src/orbits.rs"].map(PathBuf::from)
            )
            .expect("the record is read"),
            [
                format!("{one}: follows {two} in the record"),
                "runtime/orbits: names INT-, which the interpretation record does not hold"
                    .to_owned(),
                format!(
                    "docs/orbits.md: names {five}, which the interpretation record does not hold"
                ),
                format!(
                    "src/orbits.rs: names {four}, which the interpretation record does not hold"
                ),
                format!("{three}: no fixture, test, or source relies on it"),
            ]
        );
    }

    /// qti/conformance-suite#Choices of two interactions with one identifier
    #[test]
    fn a_fixture_whose_interactions_share_a_choice_names_int_016() {
        let choices = |interaction: &str, choice: &str, identifiers: [&str; 2]| {
            let [first, second] =
                identifiers.map(|identifier| format!(r#"<{choice} identifier="{identifier}"/>"#));
            format!("<{interaction}>{first}<p>{second}</p></{interaction}>")
        };
        let hottext = choices("qti-hottext-interaction", "qti-hottext", ["Mars", "Venus"]);
        let found = |order: [&str; 2], interpretations: &[&str]| {
            let directory = Scratch::new();
            let order = choices("qti-order-interaction", "qti-simple-choice", order);
            directory.write("item.xml", &format!("<body><p>{hottext}</p>{order}</body>"));
            directory.write("broken.xml", "<body>");
            let fixture = Fixture {
                id: FixtureId::new("rendering/orbits"),
                directory: directory.path().to_path_buf(),
                document: json!({ "interpretations": interpretations }),
            };
            shared_choices(&fixture).expect("the documents are read")
        };
        assert_eq!(
            found(["Earth", "Venus"], &["INT-001"]),
            [
                "rendering/orbits: item.xml gives Venus to choices of two interactions, and the fixture does not name INT-016"
            ]
        );
        assert_eq!(
            found(["Earth", "Venus"], &["INT-016"]),
            Vec::<String>::new()
        );
        assert_eq!(found(["Earth", "Jupiter"], &[]), Vec::<String>::new());
    }

    /// qti/conformance-suite#Fixture depending on a recorded reading
    #[test]
    fn a_fixture_of_a_template_location_without_its_extension_refers_to_int_001() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fixtures = fixtures::discover(&root.join(crate::FIXTURES)).expect("they are read");
        let fixture = fixtures
            .iter()
            .find(|fixture| {
                crate::read(&fixture.directory.join("item.xml"))
                    .is_ok_and(|item| item.contains(r#"/rptemplates/match_correct""#))
            })
            .expect("a fixture names the template so");
        assert_eq!(fixture.interpretations(), ["INT-001"]);
        let text = crate::read(&root.join(crate::INTERPRETATIONS)).expect("the record is read");
        let (_, rest) = text
            .split_once("\n## INT-001: ")
            .expect("the record holds it");
        let (section, _) = rest.split_once("\n## ").expect("another entry follows");
        assert!(
            section.contains("without its `.xml` extension"),
            "{section}"
        );
        assert!(section.contains("\n- **Reason:** "), "{section}");
    }
}
