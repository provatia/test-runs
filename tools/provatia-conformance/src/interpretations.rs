//! The interpretation record check: the entries of
//! `conformance/interpretations.md`, a section each, are numbered in order;
//! a fixture, a source, and a document name only entries the record holds;
//! and each entry is named by a fixture or a source.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::fixtures::Fixture;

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
        workspace.write("src/orbits.rs", &format!("// As {two} reads, and {four}."));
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
