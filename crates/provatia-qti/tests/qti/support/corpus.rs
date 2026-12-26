//! The pinned `qti-examples` corpus: its QTI 3 documents, an item, test,
//! section, or stimulus by its root start tag, and the documents
//! `conformance/corpus-exclusions.tsv` lists, which the library rejects.

use std::collections::BTreeMap;

use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, DocumentError,
};
use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

use crate::support;

/// The namespace of QTI 3.
pub(crate) const QTI: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/// The directory of the corpus, relative to the repository root.
const CORPUS: &str = "conformance/sources/qti-examples";

/// The kind of a QTI 3 document, by its root element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Item,
    Test,
    Section,
    Stimulus,
}

impl Kind {
    /// The kind of the document `path`, whose text is `text`, by its root
    /// start tag, or `None` when it has no root element, as an empty file
    /// of the corpus has none, or its root is none of the four in the QTI 3
    /// namespace. Nothing after the root start tag is read, so a document
    /// that breaks a rule further on, of XML or of the library, is
    /// classified all the same.
    fn of(path: &str, text: &str) -> Option<Self> {
        let mut reader = NsReader::from_str(text);
        let (qti, local) = loop {
            match reader.read_resolved_event() {
                Ok((namespace, Event::Start(start) | Event::Empty(start))) => {
                    let qti =
                        matches!(namespace, ResolveResult::Bound(bound) if bound.as_ref() == QTI);
                    break (qti, start.local_name().as_ref().to_owned());
                }
                Ok((_, Event::Eof)) => return None,
                Ok(_) => {}
                Err(error) => panic!("{path}: the root start tag does not read: {error}"),
            }
        };
        if !qti {
            return None;
        }
        match local.as_str() {
            "qti-assessment-item" => Some(Kind::Item),
            "qti-assessment-test" => Some(Kind::Test),
            "qti-assessment-section" => Some(Kind::Section),
            "qti-assessment-stimulus" => Some(Kind::Stimulus),
            _ => None,
        }
    }

    /// Runs the model and comparison parts of the round-trip check on the
    /// document `name`, returning the written document.
    fn round_trip(self, name: &str, text: &str) -> String {
        match self {
            Kind::Item => {
                support::round_trip(name, text, AssessmentItem::read, AssessmentItem::to_xml)
            }
            Kind::Test => {
                support::round_trip(name, text, AssessmentTest::read, AssessmentTest::to_xml)
            }
            Kind::Section => support::round_trip(
                name,
                text,
                AssessmentSection::read,
                AssessmentSection::to_xml,
            ),
            Kind::Stimulus => support::round_trip(
                name,
                text,
                AssessmentStimulus::read,
                AssessmentStimulus::to_xml,
            ),
        }
    }

    /// Reads the document whose text is `text` with the reader of its kind.
    pub(crate) fn read(self, text: &str) -> Result<(), DocumentError> {
        match self {
            Kind::Item => AssessmentItem::read(text).map(drop),
            Kind::Test => AssessmentTest::read(text).map(drop),
            Kind::Section => AssessmentSection::read(text).map(drop),
            Kind::Stimulus => AssessmentStimulus::read(text).map(drop),
        }
    }
}

/// The QTI 3 documents of the corpus, by their path below its directory,
/// with their text and kind.
pub(crate) fn documents() -> Vec<(String, String, Kind)> {
    qti_documents(CORPUS)
}

/// The QTI 3 documents under `directory`, a path relative to the repository
/// root, by their path below it, with their text and kind.
pub(crate) fn qti_documents(directory: &str) -> Vec<(String, String, Kind)> {
    support::documents_under(directory)
        .into_iter()
        .filter_map(|path| {
            let text = support::document(&path);
            let kind = Kind::of(&path, &text)?;
            let relative = path
                .strip_prefix(&format!("{directory}/"))
                .expect("the document is under the directory")
                .to_owned();
            Some((relative, text, kind))
        })
        .collect()
}

/// Runs the round-trip check on `documents`, each a name and a text, with the
/// reader and the writer of its kind, and validates what is written.
pub(crate) fn round_trip(documents: &[(&str, &str)]) {
    let written: Vec<(&str, String)> = documents
        .iter()
        .map(|(name, text)| {
            let kind =
                Kind::of(name, text).unwrap_or_else(|| panic!("{name} is no QTI 3 document"));
            (*name, kind.round_trip(name, text))
        })
        .collect();
    support::validate(&written);
}

/// The violations of each document of `conformance/corpus-exclusions.tsv`,
/// by its path below the corpus's directory, each as its first diagnostic,
/// in document order, checking that the file lists them sorted by path and
/// gives each a reason.
pub(crate) fn exclusions() -> BTreeMap<String, Vec<String>> {
    let text = support::document("conformance/corpus-exclusions.tsv");
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("document\tdiagnostic\treason"),
        "the file opens with its header"
    );
    let mut exclusions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut previous = "";
    for line in lines {
        let [document, diagnostic, reason] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("{line}: an entry is a document, a diagnostic, and a reason")
        };
        assert!(!reason.trim().is_empty(), "{document} has a reason");
        assert!(
            previous <= document,
            "the entries are sorted by path: {document}"
        );
        previous = document;
        exclusions
            .entry(document.to_owned())
            .or_default()
            .push(diagnostic.to_owned());
    }
    exclusions
}
