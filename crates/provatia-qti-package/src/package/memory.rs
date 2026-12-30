//! The memory that reading a package takes for its documents, estimated
//! from the text of each before it is taken, and held to the limit that the
//! caller gives.
//!
//! The estimates are upper bounds, measured in a release build on documents
//! that repeat each element of the QTI documents and manifests of this
//! repository, with attributes of each kind, or that make one value or text
//! long.

use provatia_qti::{AssessmentItem, Identifier};

use super::{PackagedItem, PackagedStimulus};
use crate::manifest::Manifest;
use crate::path::PackagePath;
use crate::rejection::{PackageFailure, Rejections};

/// The bytes that the parts of a document of one kind take while it is read,
/// as a tree and as a model.
#[derive(Debug, Clone, Copy)]
pub(super) struct Weights {
    element: u64,
    attribute: u64,
    /// What the first WAI-ARIA attribute of an element, `role` or one named
    /// `aria-`, takes beside: the model then has a place for each.
    aria: u64,
}

impl Weights {
    /// Of a QTI document. A rubric block with an `id` takes the most for what
    /// is counted of it, 75 %.
    pub(super) const DOCUMENT: Self = Self {
        element: 1_300,
        attribute: 250,
        aria: 1_000,
    };

    /// Of a manifest, whose model has no place for WAI-ARIA. An element of a
    /// short text takes the most for what is counted of it, 93 %.
    pub(super) const MANIFEST: Self = Self {
        element: 500,
        attribute: 450,
        aria: 0,
    };
}

/// The bytes that each byte of a document takes while the document is read:
/// the text, the tree, the model, and what makes the one of the other hold a
/// long value up to five times.
const TEXT_BYTE: u64 = 6;

/// The bytes that a separator of a document takes while the document is
/// read: it may stand between two identifiers of a list, such as
/// `aria-labelledby`, which the model holds each in a string of its own.
const SEPARATOR: u64 = 100;

/// The bytes that an item or a stimulus takes once its model is dropped,
/// beside its title, its identifier, and the members of its lists.
const PACKAGED: u64 = 2_000;

/// The bytes that a member of a list takes, beside its texts.
const MEMBER: u64 = 300;

/// The memory that the documents of a package take while it is read, and
/// when a caller reads an item or a stimulus again after that.
#[derive(Debug)]
pub(super) struct Memory {
    limit: u64,
    /// What the package holds of the documents read so far.
    held: u64,
    /// What reading the document being read takes.
    reading: u64,
    /// The most that reading a document took whose model is dropped.
    largest_dropped: u64,
    /// Whether the limit has been passed, which is reported once.
    passed: bool,
}

/// Whether a count stays within the limit: the limit when it is first
/// passed, and `None` from then on.
pub(super) type Counted = Result<(), Option<u64>>;

/// Whether `counted`, the memory of the document at `path`, stays within the
/// limit, rejecting the document when that is first passed.
pub(super) fn is_within(counted: Counted, path: &str, rejections: &mut Rejections) -> bool {
    if let Err(Some(limit_bytes)) = counted {
        rejections.push(Some(path), PackageFailure::TooMuchMemory { limit_bytes });
    }
    counted.is_ok()
}

impl Memory {
    pub(super) const fn new(limit: u64) -> Self {
        Self {
            limit,
            held: 0,
            reading: 0,
            largest_dropped: 0,
            passed: false,
        }
    }

    /// Counts the reading of a document of `bytes` that are yet to be expanded,
    /// each at the least it takes, before [`Self::read`] counts its text.
    pub(super) fn begin(&mut self, bytes: u64) -> Counted {
        self.reading = 0;
        self.expand(bytes)
    }

    /// Counts `bytes` that are yet to be expanded for the document being read,
    /// as [`Self::begin`] does.
    pub(super) fn expand(&mut self, bytes: u64) -> Counted {
        let reading = self.reading;
        self.reading = reading.saturating_add(bytes.saturating_mul(TEXT_BYTE));
        let counted = self.count(0);
        self.reading = reading;
        counted
    }

    /// Counts the reading of the document `text`, whose parts take `weights`.
    pub(super) fn read(&mut self, text: &str, weights: Weights) -> Counted {
        self.reading = 0;
        self.include(text, weights)
    }

    /// Counts the reading of `text`, which the document being read includes.
    pub(super) fn include(&mut self, text: &str, weights: Weights) -> Counted {
        self.reading = self.reading.saturating_add(reading(text, weights));
        self.count(0)
    }

    /// Counts the model of the document read, which the package holds: at
    /// most two thirds of what is counted for reading it.
    pub(super) fn hold_model(&mut self) -> Counted {
        let model = self.reading / 3 * 2;
        self.reading = 0;
        self.count(model)
    }

    /// Counts `bytes`, which the package holds of the document read in the
    /// place of its model.
    pub(super) fn drop_model(&mut self, bytes: u64) -> Counted {
        self.largest_dropped = self.largest_dropped.max(self.reading);
        self.reading = 0;
        self.count(bytes)
    }

    /// Counts `bytes` more that the package holds.
    pub(super) fn count(&mut self, bytes: u64) -> Counted {
        self.held = self.held.saturating_add(bytes);
        if self.passed {
            return Err(None);
        }
        let one = self.reading.max(self.largest_dropped);
        self.passed = self.held.saturating_add(one) > self.limit;
        if self.passed {
            return Err(Some(self.limit));
        }
        Ok(())
    }
}

/// The bytes of memory that reading the QTI document `text` takes, at most,
/// as [`Limits::document_memory_bytes`](crate::Limits) counts them, for a
/// caller that reads documents outside a package.
///
/// ```
/// let item = "<qti-assessment-item identifier='mars'/>";
/// assert!(provatia_qti_package::reading_bytes(item) > 1_500);
/// ```
#[must_use]
pub fn reading_bytes(text: &str) -> u64 {
    reading(text, Weights::DOCUMENT)
}

impl Manifest {
    /// The bytes of memory that reading the manifest takes, at most, as
    /// [`Limits::document_memory_bytes`](crate::Limits) counts them, for a
    /// caller that keeps resources of several manifests to build one package.
    #[must_use]
    pub fn reading_bytes(&self) -> u64 {
        reading(&self.to_xml(), Weights::MANIFEST)
    }
}

/// The bytes that reading `text` takes, whose parts take `weights`. A start
/// tag begins with a `<` before its name, an attribute's value with a quote
/// after its `=`, and an attribute is named as it is written, so that no
/// document holds more of any than are counted, wherever else they stand.
fn reading(text: &str, weights: Weights) -> u64 {
    let mut elements: u64 = 0;
    let mut attributes: u64 = 0;
    let mut separators: u64 = 0;
    // The last character that is not whitespace, and the last of all.
    let (mut written, mut last) = (b' ', b' ');
    for byte in text.bytes() {
        let space = byte.is_ascii_whitespace();
        elements += u64::from(last == b'<' && !matches!(byte, b'/' | b'!' | b'?'));
        attributes += u64::from(written == b'=' && matches!(byte, b'"' | b'\''));
        // A reference may stand for whitespace.
        separators += u64::from(byte == b'&' || (space && !last.is_ascii_whitespace()));
        if !space {
            written = byte;
        }
        last = byte;
    }
    let aria = text.matches("role").count() + text.matches("aria-").count();
    [
        (wide(text.len()), TEXT_BYTE),
        (elements, weights.element),
        (attributes, weights.attribute),
        (wide(aria), weights.aria),
        (separators, SEPARATOR),
    ]
    .into_iter()
    .map(|(parts, bytes)| parts.saturating_mul(bytes))
    .fold(0, u64::saturating_add)
}

/// The bytes that the variables of `item` take once its model is dropped.
pub(super) fn held_by_variables(item: &AssessmentItem) -> u64 {
    let context = item.context_declarations.iter().map(|it| &it.identifier);
    let response = item.response_declarations.iter().map(|it| &it.identifier);
    let outcome = item.outcome_declarations.iter().map(|it| &it.identifier);
    let template = item.template_declarations.iter().map(|it| &it.identifier);
    let names = context.chain(response).chain(outcome).chain(template);
    listed(names.map(Identifier::as_str))
}

/// The bytes that a package holds of `item`, beside its variables.
pub(super) fn held_by_item(item: &PackagedItem) -> u64 {
    // Each field is named, so that none is added without a count.
    let PackagedItem {
        source: _,
        identifier,
        title,
        qti_metadata,
        variables: _,
        // Each reference counted as it was resolved.
        stimulus_paths: _,
        assets: _,
        template,
        modules,
        resolution_files,
    } = item;
    let locations = modules
        .values()
        .flat_map(|module| [&module.primary, &module.fallback])
        .flatten();
    let paths = template
        .iter()
        .chain(resolution_files)
        .chain(locations.map(|location| &location.file));
    let tool = [&qti_metadata.tool_name, &qti_metadata.tool_version];
    let members = modules
        .keys()
        .map(Identifier::as_str)
        .chain(paths.map(PackagePath::as_str))
        .chain(tool.into_iter().flatten().map(String::as_str));
    held(identifier, title, members)
}

/// The bytes that a package holds of `stimulus`.
pub(super) fn held_by_stimulus(stimulus: &PackagedStimulus) -> u64 {
    let PackagedStimulus {
        source: _,
        identifier,
        title,
        // Each counted as it was resolved.
        assets: _,
    } = stimulus;
    held(identifier, title, [])
}

/// The bytes that a module resolution file of `text` holds: each location
/// it gives follows a colon.
pub(super) fn held_by_resolution_file(text: &[u8]) -> u64 {
    let locations = text.split(|byte| *byte == b':').count();
    wide(locations)
        .saturating_mul(MEMBER)
        .saturating_add(wide(text.len()).saturating_mul(2))
}

/// The bytes of a document of this `identifier` and `title`, whose lists have
/// `members`.
fn held<'t>(
    identifier: &Identifier,
    title: &str,
    members: impl IntoIterator<Item = &'t str>,
) -> u64 {
    listed(members)
        .saturating_add(wide(identifier.as_str().len()))
        .saturating_add(wide(title.len()))
        .saturating_add(PACKAGED)
}

/// The bytes that `members` take in the lists of a document.
pub(super) fn listed<'t>(members: impl IntoIterator<Item = &'t str>) -> u64 {
    members
        .into_iter()
        .map(|member| wide(member.len()).saturating_add(MEMBER))
        .fold(0, u64::saturating_add)
}

fn wide(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}
