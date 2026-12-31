//! The provenance check: a fixture cites a document and a section of it, every
//! document it cites is one of the Public sources table of
//! `conformance/README.md`, and says what the fixture quotes of it.
//! `information_model` checks the citations of that document, whose sections
//! it tells apart.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::Fixture;
use crate::Result;
use crate::information_model::{self, says, squeezed, text};

/// The documents that a fixture may cite, by name, each with the text of its
/// page, [`squeezed`], where `conformance/fetch-sources.sh` fetches it.
pub(crate) struct PublicDocuments(BTreeMap<String, Option<String>>);

impl PublicDocuments {
    /// Those in the Public sources table of `readme`, the conformance README,
    /// each page read below `sources` at the path of its address.
    pub(crate) fn new(readme: &str, sources: &Path) -> Result<Self> {
        let section = readme
            .split_once("\n## Public sources\n")
            .ok_or("the README has no Public sources section")?
            .1;
        let section = section
            .split_once("\n## ")
            .map_or(section, |(body, _)| body);
        let mut documents = BTreeMap::new();
        for row in section.lines().filter(|line| line.starts_with('|')).skip(2) {
            let mut cells = row.split('|').skip(1).map(str::trim);
            let (Some(name), Some(location)) = (cells.next(), cells.next()) else {
                continue;
            };
            let page = location
                .split_whitespace()
                .next()
                .and_then(|address| address.strip_prefix("https://"))
                .map(|path| sources.join(path))
                .filter(|path| path.is_file());
            // Some pages of W3C are in Latin-1, whose letters beyond ASCII
            // no fixture quotes.
            let said = page
                .map(|path| {
                    let page =
                        fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
                    let page = String::from_utf8_lossy(&page);
                    // A schema is quoted with its tags.
                    Ok::<_, String>(if path.extension().is_some_and(|it| it == "xsd") {
                        squeezed(&page)
                    } else {
                        squeezed(&text(&page))
                    })
                })
                .transpose()?;
            documents.insert(name.to_owned(), said);
        }
        if documents.is_empty() {
            return Err("the Public sources table of the README lists no document".into());
        }
        Ok(Self(documents))
    }

    /// Each citation of `fixture` that names no document and section, or a
    /// document that is none of these, and each quotation its page does not
    /// bear out, prefixed with the fixture's identifier.
    pub(crate) fn problems(&self, fixture: &Fixture) -> Vec<String> {
        let sources = fixture.document["sources"].as_array();
        let Some(sources) = sources.filter(|sources| !sources.is_empty()) else {
            return vec![format!("{}: cites no document", fixture.id)];
        };
        sources
            .iter()
            .enumerate()
            .filter_map(|(index, source)| {
                let stated = |member: &str| {
                    source[member]
                        .as_str()
                        .filter(|text| !text.trim().is_empty())
                };
                let problem = match (stated("document"), stated("section"), stated("quote")) {
                    (None, _, _) | (_, None, _) => {
                        format!("source {index} names no document and section")
                    }
                    (Some(name), Some(_), quote) => self.problem(index, name, quote)?,
                };
                Some(format!("{}: {problem}", fixture.id))
            })
            .collect()
    }

    /// What is wrong with source `index`, which cites the document `name`, and
    /// may `quote` it.
    fn problem(&self, index: usize, name: &str, quote: Option<&str>) -> Option<String> {
        match (self.0.get(name), quote) {
            (None, _) => Some(format!(
                "source {index} cites \"{name}\", which is not a public source listed in conformance/README.md"
            )),
            (Some(_), _) if name == information_model::NAME => None,
            (Some(None), Some(_)) => Some(format!(
                "source {index} quotes \"{name}\", whose page conformance/fetch-sources.sh does not fetch"
            )),
            (Some(Some(said)), Some(quote)) if !says(said, quote) => Some(format!(
                "\"{name}\" does not say \"{quote}\", or it is too short to look up"
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::test_material::{self, Scratch, fixture};

    /// The problems of a fixture that cites `sources`, with the page of the
    /// certification guide and an XSD alone fetched.
    fn problems(sources: &Value) -> Vec<String> {
        let fetched = Scratch::new();
        fetched.write(
            "www.imsglobal.org/spec/qti/v3p0/conf",
            "<p>A system <em>must</em> show\n&nbsp;the default-\nvalue.</p>",
        );
        fetched.write(
            "purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd",
            "<xs:element name=\"qti-prompt\"\n  minOccurs=\"0\"/>",
        );
        PublicDocuments::new(test_material::README, fetched.path())
            .expect("the README lists the public sources")
            .problems(&fixture(json!({ "sources": sources })))
    }

    /// qti/conformance-suite#Fixture without a citation
    #[test]
    fn a_fixture_without_a_document_and_a_section_is_named() {
        assert_eq!(problems(&json!([])), ["runtime/example: cites no document"]);
        for source in [
            json!({ "section": "2" }),
            json!({ "document": "CAT 1.0 REST binding", "section": " " }),
        ] {
            assert_eq!(
                problems(&json!([source])),
                ["runtime/example: source 0 names no document and section"]
            );
        }
    }

    /// qti/conformance-suite#Fixture without a citation
    #[test]
    fn a_document_cited_is_one_the_readme_lists() {
        assert_eq!(
            problems(&json!([
                { "document": "QTI 3.0.1 information model", "section": "5.30", "quote": "Anything." },
                { "document": "CAT 1.0 REST binding", "section": "2" },
                { "document": "Document", "section": "4" },
                { "document": "A members-only validator", "section": "4" },
            ])),
            ["Document", "A members-only validator"].map(|name| {
                let index = if name == "Document" { 2 } else { 3 };
                format!(
                    "runtime/example: source {index} cites \"{name}\", which is not a public source listed in conformance/README.md"
                )
            })
        );
    }

    /// qti/conformance-suite#Quotation that its document does not hold
    #[test]
    fn a_quotation_stands_in_the_page_of_its_document() {
        let quoted = |document: &str, quote: &str| {
            problems(&json!([{ "document": document, "section": "3", "quote": quote }]))
        };
        let guide = "QTI 3 Conformance Certification Guide";
        for quote in [
            "A system must show the default-value.",
            "A system must ... value.",
        ] {
            assert_eq!(quoted(guide, quote), [""; 0], "{quote}");
        }
        assert_eq!(
            quoted(
                "QTI 3.0.1 XSD",
                "<xs:element name=\"qti-prompt\" minOccurs=\"0\"/>"
            ),
            [""; 0]
        );
        assert_eq!(
            [
                quoted(guide, "A system may show the default-value."),
                quoted(guide, "value"),
                quoted(
                    "CAT 1.0 REST binding",
                    "A system must show the default-value."
                ),
            ]
            .concat(),
            [
                "runtime/example: \"QTI 3 Conformance Certification Guide\" does not say \"A system may show the default-value.\", or it is too short to look up",
                "runtime/example: \"QTI 3 Conformance Certification Guide\" does not say \"value\", or it is too short to look up",
                "runtime/example: source 0 quotes \"CAT 1.0 REST binding\", whose page conformance/fetch-sources.sh does not fetch",
            ]
        );
    }
}
