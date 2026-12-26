//! QTI documents of the four kinds of content, each read as the kind that
//! its root element names.

use provatia_qti::xml::Element;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, CappedList, Diagnostic,
    DocumentError, Identifier, OutcomeDeclaration, ResponseProcessing,
};
use provatia_qti_package::reading_bytes;

use crate::api::problem::{ApiError, Code, Invalid};
use crate::id::ContentKind;

/// A QTI document of a kind of content.
#[derive(Debug)]
pub(super) enum Document {
    /// An assessment item.
    Item(AssessmentItem),
    /// An assessment test, read without the section documents its references
    /// name, which pinning reads it with.
    Test(AssessmentTest),
    /// A section document.
    Section(AssessmentSection),
    /// A shared stimulus.
    Stimulus(AssessmentStimulus),
}

/// What a document takes with its parts in place, in bytes.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub(super) struct Measure {
    /// The memory that it takes once read.
    #[sqlx(try_from = "i64")]
    pub(super) memory: u64,
    /// The length of its text.
    #[sqlx(try_from = "i64")]
    pub(super) text_bytes: u64,
}

impl Measure {
    /// What the document `xml` takes.
    pub(super) fn of(xml: &str) -> Self {
        Self {
            memory: reading_bytes(xml),
            text_bytes: u64::try_from(xml.len()).unwrap_or(u64::MAX),
        }
    }
}

impl Document {
    /// Reads the document whose tree is `root`, its inclusions resolved, as
    /// the kind its root element names.
    ///
    /// # Errors
    ///
    /// Rejects it with every violation found, and one whose root element
    /// names no kind of content.
    pub(super) fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        match root.name.local.as_str() {
            "qti-assessment-item" => AssessmentItem::read_tree(root).map(Self::Item),
            "qti-assessment-test" => {
                AssessmentTest::read_tree_with_sections(root, |_, _| None).map(Self::Test)
            }
            "qti-assessment-section" => AssessmentSection::read_tree(root).map(Self::Section),
            "qti-assessment-stimulus" => AssessmentStimulus::read_tree(root).map(Self::Stimulus),
            _ => {
                let mut diagnostics = CappedList::new(1);
                diagnostics.push(Diagnostic::new(
                    root.position,
                    format!(
                        "the root element is {}; expected qti-assessment-item, qti-assessment-test, qti-assessment-section, or qti-assessment-stimulus",
                        root.qualified
                    ),
                ));
                Err(DocumentError::new(diagnostics))
            }
        }
    }

    /// The kind of content it is.
    pub(super) fn kind(&self) -> ContentKind {
        match self {
            Self::Item(_) => ContentKind::Item,
            Self::Test(_) => ContentKind::Test,
            Self::Section(_) => ContentKind::Section,
            Self::Stimulus(_) => ContentKind::Stimulus,
        }
    }

    /// The QTI identifier it declares.
    pub(super) fn qti_identifier(&self) -> &Identifier {
        match self {
            Self::Item(item) => &item.identifier,
            Self::Test(test) => &test.identifier,
            Self::Section(section) => &section.identifier,
            Self::Stimulus(stimulus) => &stimulus.identifier,
        }
    }

    /// The title it declares.
    pub(super) fn title(&self) -> &str {
        match self {
            Self::Item(item) => &item.title,
            Self::Test(test) => &test.title,
            Self::Section(section) => &section.title,
            Self::Stimulus(stimulus) => &stimulus.title,
        }
    }

    /// What it takes.
    pub(super) fn measure(&self) -> Measure {
        Measure::of(&match self {
            Self::Item(item) => item.to_xml(),
            Self::Test(test) => test.to_xml(),
            Self::Section(section) => section.to_xml(),
            Self::Stimulus(stimulus) => stimulus.to_xml(),
        })
    }

    /// The outcome variables it declares, as an item and a test do.
    pub(super) fn outcomes(&self) -> &[OutcomeDeclaration] {
        match self {
            Self::Item(item) => &item.outcome_declarations,
            Self::Test(test) => &test.outcome_declarations,
            Self::Section(_) | Self::Stimulus(_) => &[],
        }
    }

    /// The `href` of each reference to other content that it holds, unless
    /// it is a test, whose versions pin what they refer to.
    pub(super) fn references(&self) -> Vec<&str> {
        match self {
            Self::Item(item) => item
                .stimulus_refs
                .iter()
                .map(|stimulus| stimulus.href.as_str())
                .collect(),
            Self::Section(section) => {
                let items = section.item_refs().into_iter().map(|item| &item.href);
                let sections = section.section_refs().into_iter();
                items
                    .chain(sections.map(|section| &section.href))
                    .map(String::as_str)
                    .collect()
            }
            Self::Test(_) | Self::Stimulus(_) => Vec::new(),
        }
    }

    /// The template that its response processing takes its rules from when it
    /// is an item and the template is not standard, with its
    /// `template-location`.
    pub(super) fn own_template(&self) -> Option<(String, Option<String>)> {
        let Self::Item(item) = self else { return None };
        let processing = item.response_processing.as_ref()?;
        let template = processing.used_template()?;
        match processing.standard_template() {
            Some(_) => None,
            None => Some((template.to_owned(), processing.template_location.clone())),
        }
    }
}

/// Gives `item` the rules of `template` as its response processing, in the
/// place of its reference to the template, and reads it again so that it is
/// checked as a document of its own would be.
///
/// # Errors
///
/// Rejects the item scored by `template` with every violation.
pub(super) fn score_by(
    item: &mut AssessmentItem,
    template: &ResponseProcessing,
) -> Result<(), DocumentError> {
    if let Some(processing) = &mut item.response_processing {
        processing.template = None;
        processing.template_location = None;
        processing.rules.clone_from(&template.rules);
    }
    AssessmentItem::read(&item.to_xml()).map(drop)
}

/// Defines how the model of each kind is taken from a document, which is
/// handed back when it is of another kind.
macro_rules! taken_from_documents {
    ($($kind:ident: $model:ty),+) => {
        $(impl TryFrom<Document> for $model {
            type Error = Document;

            fn try_from(document: Document) -> Result<Self, Document> {
                match document {
                    Document::$kind(model) => Ok(model),
                    other => Err(other),
                }
            }
        })+
    };
}

taken_from_documents! {
    Item: AssessmentItem,
    Test: AssessmentTest,
    Section: AssessmentSection,
    Stimulus: AssessmentStimulus
}

/// The problem of a document that does not read as content: each violation
/// at its line and column.
pub(super) fn invalid(diagnostics: DocumentError) -> ApiError {
    refused(
        "the document is not valid QTI 3.0.1; errors lists each violation",
        diagnostics,
    )
}

/// The refusal of a document for the reason `detail`, with each of
/// `diagnostics` at its line and column.
pub(super) fn refused(detail: &str, diagnostics: DocumentError) -> ApiError {
    let omitted = diagnostics.omitted();
    ApiError::new(Code::InvalidContent, detail)
        .with_errors(diagnostics.into_iter().map(|diagnostic| Invalid::Content {
            line: diagnostic.position().line(),
            column: diagnostic.position().column(),
            detail: diagnostic.message().to_owned(),
        }))
        .with_omitted(omitted)
}
