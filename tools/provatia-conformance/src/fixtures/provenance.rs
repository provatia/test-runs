//! The provenance check: every document a fixture cites is one of the
//! Public sources table of `conformance/README.md`. The JSON Schema of the
//! fixture formats requires that it cite one and a section of it.

use std::collections::BTreeSet;

use serde_json::Value;

use super::Fixture;
use crate::Result;

/// The document names in the Public sources table of the conformance README.
pub(crate) fn public_documents(readme: &str) -> Result<BTreeSet<String>> {
    let section = readme
        .split_once("\n## Public sources\n")
        .ok_or("the README has no Public sources section")?
        .1;
    let section = section
        .split_once("\n## ")
        .map_or(section, |(body, _)| body);
    let names: BTreeSet<String> = section
        .lines()
        .filter(|line| line.starts_with('|'))
        .skip(2)
        .filter_map(|row| row.split('|').nth(1))
        .map(|cell| cell.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        return Err("the Public sources table of the README lists no document".into());
    }
    Ok(names)
}

/// Each document `fixture` cites that is not among `documents`, prefixed
/// with its identifier.
pub(crate) fn problems(fixture: &Fixture, documents: &BTreeSet<String>) -> Vec<String> {
    fixture
        .document
        .get("sources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, source)| {
            let name = source.get("document")?.as_str()?;
            (!documents.contains(name)).then(|| {
                format!(
                    "{}: source {index} cites \"{name}\", which is not a public source listed in conformance/README.md",
                    fixture.id
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{self, fixture};

    #[test]
    fn public_documents_are_read_from_the_readme_table() {
        let documents =
            public_documents(test_material::README).expect("the README lists the public sources");
        assert!(
            documents.contains("QTI 3.0.1 information model"),
            "{documents:?}"
        );
        assert!(documents.contains("CAT 1.0 REST binding"), "{documents:?}");
        assert!(!documents.contains("Document"), "{documents:?}");
    }

    #[test]
    fn citation_of_an_unlisted_document_fails() {
        let documents =
            public_documents(test_material::README).expect("the README lists the public sources");
        let cited = fixture(json!({ "sources": [
            { "document": "QTI 3.0.1 information model", "section": "qti-choice-interaction" },
            { "document": "A members-only validator", "section": "4" },
        ]}));
        assert_eq!(
            problems(&cited, &documents),
            [
                "runtime/example: source 1 cites \"A members-only validator\", which is not a public source listed in conformance/README.md"
            ]
        );
    }
}
