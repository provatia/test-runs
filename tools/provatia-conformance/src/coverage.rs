//! The coverage check: each element and attribute the QTI 3.0.1 XSD admits in
//! a document stands in a document of a fixture, or in the coverage
//! exclusions, the list of those no fixture shows and why.

use std::collections::BTreeSet;

use provatia_qti::xml::{self, Element};

use crate::Result;
use crate::fixtures::Fixture;
use crate::xsd::{Entry, Schema};

/// The header row of the coverage exclusions.
const HEADER: &str = "entries\treason";

/// A problem for each entry of `schema` that no document of `fixtures` holds
/// and `exclusions`, the text of the coverage exclusions, does not name, and
/// for each name there that matches none of the entries left.
pub(crate) fn problems(
    schema: &Schema<'_>,
    fixtures: &[Fixture],
    exclusions: &str,
) -> Result<Vec<String>> {
    let mut lacking = schema.entries(schema.globals()?)?;
    for fixture in fixtures {
        for document in fixture.documents()? {
            // The check of the fixture's features reports one that must read
            // and does not.
            if let Ok(root) = xml::parse(&crate::read(&document)?) {
                remove_held(schema, &root, &mut lacking);
            }
        }
    }
    let mut lines = exclusions.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("the coverage exclusions start with the header {HEADER:?}").into());
    }
    let mut problems = Vec::new();
    for line in lines {
        let (names, reason) = line.split_once('\t').unwrap_or((line, ""));
        if reason.is_empty() {
            problems.push(format!("the coverage exclusions give no reason: {line}"));
        }
        for name in names.split(' ') {
            let before = lacking.len();
            lacking.retain(|entry| !matches(name, entry));
            if lacking.len() == before {
                problems.push(format!(
                    "the coverage exclusions name {name}, which nothing without a fixture matches"
                ));
            }
        }
    }
    problems.extend(lacking.iter().map(|entry| {
        format!(
            "no document of a fixture holds {entry}, and the coverage exclusions do not say why"
        )
    }));
    Ok(problems)
}

/// Removes from `lacking` the entries that `element` and what it holds are.
fn remove_held(schema: &Schema<'_>, element: &Element, lacking: &mut BTreeSet<Entry>) {
    if let Some(name) = schema.written(&element.name) {
        for attribute in &element.attributes {
            lacking.remove(&Entry::new(&name, Some(&attribute.qualified)));
        }
        lacking.remove(&Entry::new(&name, None));
    }
    for child in element.elements() {
        remove_held(schema, child, lacking);
    }
}

/// Whether `name`, an `element` or an `element/@attribute` in which a `*` at
/// the end of either stands for anything, matches `entry`.
fn matches(name: &str, entry: &Entry) -> bool {
    let part = |pattern: &str, text: &str| match pattern.strip_suffix('*') {
        Some(start) => text.starts_with(start),
        None => text == pattern,
    };
    match (name.split_once("/@"), &entry.attribute) {
        (Some((element, attribute)), Some(named)) => {
            part(element, &entry.element) && part(attribute, named)
        }
        (None, None) => part(name, &entry.element),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures::FixtureId;
    use crate::test_material::Scratch;

    /// A schema of a body that holds paragraphs and formulas of another
    /// namespace.
    const SCHEMA: &str = r#"
        <xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns="urn:body" xmlns:m="urn:math"
            targetNamespace="urn:body" elementFormDefault="qualified">
          <xs:element name="body">
            <xs:complexType>
              <xs:choice><xs:element name="p" type="Paragraph"/><xs:element ref="m:math"/></xs:choice>
              <xs:attribute name="class"/>
            </xs:complexType>
          </xs:element>
          <xs:complexType name="Paragraph">
            <xs:attribute name="id"/><xs:attribute name="label"/><xs:attribute ref="xml:lang"/>
          </xs:complexType>
        </xs:schema>"#;

    /// The problems of a suite whose one fixture holds `document`, beside a
    /// file that is no XML, with `exclusions` below the header.
    fn found(document: &str, exclusions: &str) -> Vec<String> {
        let root = xml::parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let directory = Scratch::new();
        directory.write("body.xml", document);
        directory.write("broken.xml", "<body xmlns=\"urn:body\" class=\"\">");
        let fixture = Fixture {
            id: FixtureId::new("rendering/orbits"),
            directory: directory.path().to_path_buf(),
            document: json!({}),
        };
        problems(&schema, &[fixture], &format!("{HEADER}\n{exclusions}"))
            .expect("the documents are read")
    }

    /// qti/conformance-suite#Element without a fixture
    #[test]
    fn an_element_or_attribute_without_a_fixture_or_a_reason_is_named() {
        let document =
            r#"<b:body xmlns:b="urn:body" class="orbits"><b:p id="a" xml:lang="id"/></b:body>"#;
        assert_eq!(
            found(document, "*/@label\tRead by no one.\n"),
            ["no document of a fixture holds m:math, and the coverage exclusions do not say why"]
        );
        assert_eq!(
            found(
                r#"<body xmlns="urn:body"><math xmlns="urn:math"/></body>"#,
                "p/@*\tNone.\n"
            ),
            [
                "no document of a fixture holds body/@class, and the coverage exclusions do not say why",
                "no document of a fixture holds p, and the coverage exclusions do not say why",
            ]
        );
        assert_eq!(
            found(
                r#"<body xmlns="urn:body" class="orbits"><math xmlns="urn:math"/></body>"#,
                "p p/@*\tNone.\n"
            ),
            Vec::<String>::new()
        );
    }

    /// qti/conformance-suite#Reason that nothing needs
    #[test]
    fn a_reason_that_nothing_needs_or_that_is_none_is_a_problem() {
        let document = r#"<body xmlns="urn:body" class="orbits"><p id="a" label="b" xml:lang="id"/><math xmlns="urn:math"/></body>"#;
        assert_eq!(found(document, ""), Vec::<String>::new());
        assert_eq!(
            found(document, "p/@label p/@orbit\tRead by no one.\n"),
            [
                "the coverage exclusions name p/@label, which nothing without a fixture matches",
                "the coverage exclusions name p/@orbit, which nothing without a fixture matches",
            ]
        );
        assert_eq!(
            found(&document.replace(r#" id="a""#, ""), "p/@id\n"),
            ["the coverage exclusions give no reason: p/@id"]
        );
    }
}
