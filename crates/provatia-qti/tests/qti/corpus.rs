//! The pinned `qti-examples` corpus: each of its QTI 3 documents, an item,
//! test, section, or stimulus by its root start tag, passes the round-trip
//! check, and its output validates against the XSD, except those
//! `conformance/corpus-exclusions.tsv` lists, each of which the library
//! rejects with the violations listed.

use std::collections::BTreeMap;

use crate::support;
use crate::support::corpus::{self, Kind};

/// The violations `diagnostics` report, each as its first diagnostic: a
/// violation repeated in a document, such as an attribute the XSD does not
/// declare on several of its elements, is listed once.
fn violations(diagnostics: Vec<String>) -> Vec<String> {
    let mut messages = Vec::new();
    diagnostics
        .into_iter()
        .filter(|diagnostic| {
            let (_, message) = diagnostic
                .split_once(": ")
                .expect("a diagnostic is a position and a message");
            let first = !messages.contains(&message.to_owned());
            if first {
                messages.push(message.to_owned());
            }
            first
        })
        .collect()
}

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn every_document_of_the_corpus_not_excluded_round_trips() {
    let excluded = corpus::exclusions();
    let corpus = corpus::documents();
    let written: Vec<(&str, String)> = corpus
        .iter()
        .filter(|(path, ..)| !excluded.contains_key(path))
        .map(|(path, text, kind)| (path.as_str(), kind.round_trip(path, text)))
        .collect();
    assert!(
        written.len() > excluded.len(),
        "the corpus holds QTI 3 documents"
    );
    support::validate(&written);
}

#[test]
fn every_excluded_document_is_rejected_with_the_violations_listed() {
    let corpus: BTreeMap<String, (String, Kind)> = corpus::documents()
        .into_iter()
        .map(|(path, text, kind)| (path, (text, kind)))
        .collect();
    for (document, listed) in corpus::exclusions() {
        let (text, kind) = corpus
            .get(&document)
            .unwrap_or_else(|| panic!("{document} is not a QTI 3 document of the corpus"));
        let Err(error) = kind.read(text) else {
            panic!("{document} reads, though it is excluded");
        };
        assert_eq!(violations(support::located(error)), listed, "{document}");
    }
}
