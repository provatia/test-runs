//! Opening the session of a fixture from the documents its subject names.

use std::collections::BTreeMap;
use std::error::Error;
use std::iter;
use std::path::Path;
use std::time::Duration;

use bytes::Bytes;
use provatia_qti::pnp::{AdditionalTime, PnpDocument};
use provatia_qti::xml::{self, Element};
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentSectionRef, AssessmentTest, BaseType, Cardinality,
    ContextDeclaration, Identifier, ResponseProcessing, binding,
};
use provatia_qti_package::{
    Limits, PackagePath, PackagedFile, package_path, resolve_href, resolve_inclusions,
};
use provatia_qti_runtime::{
    Context, ImageFile, ItemContent, ItemImages, ItemSession, ItemSetup, PartWindow, TestContent,
    TestContentError, TestSession, TestSetup, Timestamp, image_files,
};
use serde_json::Value as Json;

use crate::timestamp;

/// The session of the fixture being run.
#[derive(Debug)]
pub enum OpenSession {
    /// A session of an item.
    Item {
        /// The content of the item.
        content: Box<ItemContent>,
        /// The content it was opened with, once the session was re-evaluated
        /// against another version.
        delivered: Option<Box<ItemContent>>,
        /// The session.
        session: Box<ItemSession>,
    },
    /// A session of a test.
    Test {
        /// The content of the test.
        content: Box<TestContent>,
        /// The session.
        session: Box<TestSession>,
    },
}

/// Opens the session of an open request, with the time it is created at.
///
/// # Errors
///
/// Returns that the runtime rejects the session's creation, that it does
/// not run the session, or why the request cannot be answered.
pub fn open(request: &Json) -> Result<(OpenSession, Timestamp), OpenError> {
    let session = &request["session"];
    let seed = session["seed"].as_u64().ok_or("the session has no seed")?;
    let at = session["at"]
        .as_str()
        .and_then(timestamp::parse_timestamp)
        .ok_or("the session has no RFC 3339 time it is created at")?;
    let subject = &request["subject"];
    if let Some(path) = subject.get("item").and_then(Json::as_str) {
        let content = item_content(path, read_document(path, AssessmentItem::read)?)?;
        let setup = ItemSetup {
            seed,
            context: context(session.get("context"), |identifier| {
                declared(content.item().context_declaration(identifier))
            })?,
            template_defaults: BTreeMap::new(),
            validate_responses: false,
            max_attempts: 1,
        };
        // The protocol's answer to a rejected creation carries no reason.
        let session = ItemSession::with_setup(&content, setup).map_err(|_| OpenError::Rejected)?;
        let open = OpenSession::Item {
            content: Box::new(content),
            delivered: None,
            session: Box::new(session),
        };
        return Ok((open, at));
    }
    let path = subject
        .get("test")
        .and_then(Json::as_str)
        .ok_or("the subject names neither an item nor a test")?;
    let content = test_content(Path::new(path))?;
    let supplied = context(session.get("context"), |identifier| {
        let test = content
            .test()
            .context_declarations
            .iter()
            .find(|declaration| declaration.identifier == *identifier);
        declared(test).or_else(|| {
            content.test().item_refs().find_map(|item_ref| {
                let item = content.item(&item_ref.identifier)?;
                declared(item.item().context_declaration(identifier))
            })
        })
    })?;
    let setup = TestSetup {
        seed,
        context: supplied,
        additional_time: match subject.get("pnp").and_then(Json::as_str) {
            Some(path) => AdditionalTime::declared(&read_document(path, PnpDocument::read)?)
                .map_err(|_| OpenError::Rejected)?,
            None => None,
        },
        unit_additional_time: session
            .get("additionalSeconds")
            .map(additional_seconds)
            .transpose()?
            .unwrap_or_default(),
        exposure: None,
        part_schedule: session
            .get("partSchedule")
            .map(part_schedule)
            .transpose()?
            .unwrap_or_default(),
    };
    // The protocol's answer to a rejected creation carries no reason.
    let session = TestSession::with_setup(&content, at, setup).map_err(|_| OpenError::Rejected)?;
    let open = OpenSession::Test {
        content: Box::new(content),
        session: Box::new(session),
    };
    Ok((open, at))
}

/// Opens the session of the document at `path` under
/// `conformance/fixtures/runtime/`, an item or a test as `kind` says,
/// created when the fixtures start with the seed 1, as the runner's open
/// request does.
///
/// # Errors
///
/// Returns why the session does not open, as [`open`] does.
pub fn open_fixture(kind: &str, path: &str) -> Result<OpenSession, OpenError> {
    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/fixtures/runtime")
        .join(path);
    open(&serde_json::json!({
        "subject": { kind: document.to_string_lossy() },
        "session": { "at": "2026-01-05T09:00:00Z", "seed": 1 },
    }))
    .map(|(open, _)| open)
}

/// The content of the item at `path`, another version of an item to
/// re-evaluate a session against.
///
/// # Errors
///
/// Returns why the document does not read, or the runtime does not run it.
pub fn version(path: &str) -> Result<ItemContent, ContentError> {
    item_content(path, read_document(path, AssessmentItem::read)?)
}

/// Why an open request opened no session.
#[derive(Debug)]
pub enum OpenError {
    /// The runtime rejected the creation of the session: the protocol's
    /// `rejected`.
    Rejected,
    /// The runtime does not run the session, for the reason given: the
    /// protocol's `pending`.
    Pending(String),
    /// The request cannot be answered, for the reason given: the protocol's
    /// `error`.
    Error(String),
}

impl From<String> for OpenError {
    fn from(message: String) -> Self {
        OpenError::Error(message)
    }
}

impl From<&str> for OpenError {
    fn from(message: &str) -> Self {
        OpenError::Error(message.to_owned())
    }
}

impl From<ContentError> for OpenError {
    fn from(error: ContentError) -> Self {
        match error {
            ContentError::Pending(reason) => OpenError::Pending(reason),
            ContentError::Error(message) => OpenError::Error(message),
        }
    }
}

/// Why the content of an item was not made.
#[derive(Debug)]
pub enum ContentError {
    /// The runtime does not run the item, for the reason given: the
    /// protocol's `pending`.
    Pending(String),
    /// The document cannot be read, for the reason given: the protocol's
    /// `error`.
    Error(String),
}

/// The text of `error`, then that of each of its causes, which an error
/// leaves out of its own.
pub(crate) fn with_causes(error: &(dyn Error + 'static)) -> String {
    let errors = iter::successors(Some(error), |&error| error.source());
    let texts: Vec<_> = errors.map(ToString::to_string).collect();
    texts.join(": ")
}

impl From<String> for ContentError {
    fn from(message: String) -> Self {
        ContentError::Error(message)
    }
}

impl From<&str> for ContentError {
    fn from(message: &str) -> Self {
        ContentError::Error(message.to_owned())
    }
}

/// The content of the test at `path`: the test with the section documents
/// its section references include and the items its item references name,
/// each document read with what its `xi:include`s include. The files of the
/// test's directory are the package whose paths the references name.
fn test_content(path: &Path) -> Result<TestContent, OpenError> {
    let directory = path.parent().ok_or("the test has no directory")?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the test has no file name")?;
    let files = package_files(directory)?;
    let test_tree = included_tree(&files, name)?;
    // The test is read once to find its section references, and again with
    // their documents, which reading checks with it.
    let unchecked = AssessmentTest::read_tree_with_sections(&test_tree, |_, _| None)
        .map_err(|diagnostics| format!("{name} does not read:\n{diagnostics}"))?;
    // Each document waiting to be read comes with the documents whose
    // references led to it, so that a cycle of references is refused.
    let mut pending: Vec<(Identifier, String, Vec<String>)> =
        section_documents(name, unchecked.section_refs())?
            .into_iter()
            .map(|(reference, path)| (reference, path, vec![name.to_owned()]))
            .collect();
    let mut documents = BTreeMap::new();
    let mut sections: BTreeMap<Identifier, AssessmentSection> = BTreeMap::new();
    let mut item_paths: Vec<(Identifier, String)> = unchecked
        .item_refs()
        .map(|item_ref| Ok((item_ref.identifier.clone(), resolved(name, &item_ref.href)?)))
        .collect::<Result<_, String>>()?;
    while let Some((reference, document_path, mut referrers)) = pending.pop() {
        if referrers.contains(&document_path) {
            return Err(format!(
                "the section references of {name} form a cycle through {document_path}"
            )
            .into());
        }
        let tree = included_tree(&files, &document_path)?;
        let section = AssessmentSection::read_tree(&tree)
            .map_err(|diagnostics| format!("{document_path} does not read:\n{diagnostics}"))?;
        referrers.push(document_path.clone());
        pending.extend(
            section_documents(&document_path, section.section_refs())?
                .into_iter()
                .map(|(reference, path)| (reference, path, referrers.clone())),
        );
        for item_ref in section.item_refs() {
            item_paths.push((
                item_ref.identifier.clone(),
                resolved(&document_path, &item_ref.href)?,
            ));
        }
        documents.insert(document_path, section.clone());
        sections.insert(reference, section);
    }
    let test = AssessmentTest::read_tree_with_sections(&test_tree, |referrer, href| {
        let document = resolve_href(referrer.unwrap_or(name), href)?;
        documents
            .get_key_value(document.as_str())
            .map(|(name, section)| (name.as_str(), section))
    })
    .map_err(|diagnostics| format!("{name} does not read:\n{diagnostics}"))?;
    let mut items = BTreeMap::new();
    for (reference, item_path) in item_paths {
        let item = AssessmentItem::read_tree(&included_tree(&files, &item_path)?)
            .map_err(|diagnostics| format!("{item_path} does not read:\n{diagnostics}"))?;
        let images = images(&item, &item_path, |path| {
            files.get(path).map(PackagedFile::bytes)
        });
        items.insert(reference, (item, images));
    }
    TestContent::with_images(test, &sections, items).map_err(|error| match &error {
        TestContentError::Unsupported(unsupported) => OpenError::Pending(with_causes(unsupported)),
        TestContentError::NoItems => OpenError::Rejected,
        TestContentError::MissingSection(_)
        | TestContentError::NestedInItself(_)
        | TestContentError::MissingItem(_)
        | TestContentError::TemplateDefault { .. } => OpenError::Error(error.to_string()),
    })
}

/// The files below `directory`, at any depth, by their paths from it, as
/// package paths: a fixture's documents beside its test, or a package whose
/// items lie in directories of their own.
fn package_files(directory: &Path) -> Result<BTreeMap<PackagePath, PackagedFile>, String> {
    let mut files = BTreeMap::new();
    collect_files(directory, "", &mut files)?;
    Ok(files)
}

/// Adds each file below `directory`, whose package path is `prefix`, to
/// `files`.
fn collect_files(
    directory: &Path,
    prefix: &str,
    files: &mut BTreeMap<PackagePath, PackagedFile>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", directory.display()))?;
        let file = entry.path();
        let name = entry.file_name();
        let name = name
            .to_str()
            .map(|name| format!("{prefix}{name}"))
            .ok_or_else(|| format!("{} is no package path", file.display()))?;
        if file.is_dir() {
            collect_files(&file, &format!("{name}/"), files)?;
            continue;
        }
        let path =
            package_path(&name).ok_or_else(|| format!("{} is no package path", file.display()))?;
        let octets =
            std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        files.insert(path, Bytes::from(octets).into());
    }
    Ok(())
}

/// The tree of the document at `path` among `files`, with what its
/// `xi:include`s include.
fn included_tree(
    files: &BTreeMap<PackagePath, PackagedFile>,
    path: &str,
) -> Result<Element, String> {
    let (package_path, file) = files
        .get_key_value(path)
        .ok_or_else(|| format!("{path} is no file of the fixture"))?;
    let octets = file.bytes();
    let text = std::str::from_utf8(&octets).map_err(|error| format!("{path}: {error}"))?;
    let mut tree =
        xml::parse(text).map_err(|diagnostics| format!("{path} does not parse:\n{diagnostics}"))?;
    resolve_inclusions(&mut tree, package_path, files, Limits::default())
        .map_err(|error| format!("{path}: {error}"))?;
    Ok(tree)
}

/// The identifier of each of `references`, the section references of the
/// document at `referrer`, with the package path of its document.
fn section_documents(
    referrer: &str,
    references: Vec<&AssessmentSectionRef>,
) -> Result<Vec<(Identifier, String)>, String> {
    references
        .into_iter()
        .map(|section_ref| {
            Ok((
                section_ref.identifier.clone(),
                resolved(referrer, &section_ref.href)?,
            ))
        })
        .collect()
}

/// The package path the reference `href` of the document at `referrer`
/// names.
fn resolved(referrer: &str, href: &str) -> Result<String, String> {
    resolve_href(referrer, href)
        .map(|path| path.as_str().to_owned())
        .ok_or_else(|| format!("{href} names no file of the fixture"))
}

/// The context `context`, the session's `context` member, gives a session:
/// the fields of `QTI_CONTEXT` and the values of context variables, each
/// read by the cardinality and base type `declaration` gives its variable.
fn context(
    context: Option<&Json>,
    declaration: impl Fn(&Identifier) -> Option<(Cardinality, Option<BaseType>)>,
) -> Result<Context, OpenError> {
    let Some(context) = context else {
        return Ok(Context::default());
    };
    let field = |name: &str| context.get(name).and_then(Json::as_str).map(str::to_owned);
    let mut variables = BTreeMap::new();
    for (name, value) in context
        .get("variables")
        .and_then(Json::as_object)
        .into_iter()
        .flatten()
    {
        let identifier: Identifier = name
            .parse()
            .map_err(|_| format!("{name} is not an identifier"))?;
        let (cardinality, base_type) = declaration(&identifier)
            .ok_or_else(|| format!("no document declares a context variable {identifier}"))?;
        let value = binding::from_json(value, cardinality, base_type)
            .map_err(|error| format!("the context value of {identifier}: {error}"))?;
        variables.insert(identifier, value);
    }
    Ok(Context {
        test_identifier: field("testIdentifier"),
        candidate_identifier: field("candidateIdentifier"),
        environment_identifier: field("environmentIdentifier"),
        variables,
    })
}

/// The cardinality and base type of the context variable `declaration`
/// declares, if any.
fn declared(declaration: Option<&ContextDeclaration>) -> Option<(Cardinality, Option<BaseType>)> {
    declaration.map(|declaration| (declaration.cardinality, declaration.base_type))
}

/// The content of `item`, read from `path`: with the document its
/// `template-location` names, relative to `path`, when it names a template
/// that is not a standard one, and otherwise with the image files of its
/// directory that it names.
fn item_content(path: &str, item: AssessmentItem) -> Result<ItemContent, ContentError> {
    let location = item
        .response_processing
        .as_ref()
        .filter(|processing| processing.standard_template().is_none())
        .and_then(|processing| processing.template_location.as_ref());
    let directory = Path::new(path)
        .parent()
        .ok_or("the item has no directory")?;
    let content = match location {
        None => {
            let name = Path::new(path)
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("the item has no file name")?;
            let images = images(&item, name, |file| {
                std::fs::read(directory.join(file)).ok().map(Bytes::from)
            });
            ItemContent::with_images(item, &images)
        }
        Some(location) => {
            let template = read_document(
                &directory.join(location).to_string_lossy(),
                ResponseProcessing::read,
            )?;
            ItemContent::with_template(item, &template)
        }
    };
    content.map_err(|unsupported| ContentError::Pending(with_causes(&unsupported)))
}

/// The image files the runtime reads for `item`, the document at the
/// package path `path`, as it identifies them: each URL the item writes
/// that names a file `file` gives by its package path, and whose content
/// is an image.
fn images(item: &AssessmentItem, path: &str, file: impl Fn(&str) -> Option<Bytes>) -> ItemImages {
    image_files(item)
        .into_iter()
        .filter_map(|href| {
            let bytes = file(resolve_href(path, href)?.as_str())?;
            Some((href.to_owned(), ImageFile::identify(&bytes)?))
        })
        .collect()
}

/// The seconds added to each timed unit that `added`, the session's
/// `additionalSeconds` member, names.
fn additional_seconds(added: &Json) -> Result<BTreeMap<Identifier, Duration>, String> {
    let units = added
        .as_object()
        .ok_or_else(|| format!("{added} is no object of seconds by unit"))?;
    units
        .iter()
        .map(|(unit, seconds)| {
            let unit = unit
                .parse::<Identifier>()
                .map_err(|_| format!("{unit} is no identifier"))?;
            let seconds = seconds
                .as_u64()
                .ok_or_else(|| format!("{seconds} is no number of seconds"))?;
            Ok((unit, Duration::from_secs(seconds)))
        })
        .collect()
}

/// The windows of the test parts `schedule` gives, an array of objects of
/// a `testPart` with its `opensAt` and `closesAt`, RFC 3339 times.
fn part_schedule(schedule: &Json) -> Result<BTreeMap<Identifier, PartWindow>, String> {
    let entries = schedule
        .as_array()
        .ok_or_else(|| format!("{schedule} is no array of test parts"))?;
    entries
        .iter()
        .map(|entry| {
            let part = entry["testPart"]
                .as_str()
                .and_then(|part| part.parse::<Identifier>().ok())
                .ok_or_else(|| format!("{entry} names no test part"))?;
            let time = |member: &str| {
                entry[member]
                    .as_str()
                    .and_then(timestamp::parse_timestamp)
                    .ok_or_else(|| format!("{entry} has no RFC 3339 time in {member}"))
            };
            Ok((
                part,
                PartWindow {
                    opens: time("opensAt")?,
                    closes: time("closesAt")?,
                },
            ))
        })
        .collect()
}

/// The document at `path`, read by `read`.
fn read_document<T, E: std::fmt::Display>(
    path: &str,
    read: impl Fn(&str) -> Result<T, E>,
) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    read(&text).map_err(|diagnostics| format!("{path} does not read:\n{diagnostics}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Why the session of the document at `path`, an item or a test as
    /// `kind` says, does not open: pending with its reason, or rejected.
    fn not_opened(kind: &str, path: &str) -> String {
        match open_fixture(kind, path) {
            Ok(_) => panic!("{path} opens"),
            Err(OpenError::Rejected) => "rejected".to_owned(),
            Err(OpenError::Pending(reason)) => format!("pending: {reason}"),
            Err(OpenError::Error(message)) => panic!("{path}: {message}"),
        }
    }

    /// qti/test-processing#Test whose only section references no item
    #[test]
    fn a_test_that_presents_no_item_is_rejected() {
        assert_eq!(
            not_opened("test", "test-structure/no-item/test.xml"),
            "rejected"
        );
    }

    #[test]
    fn an_item_and_a_test_the_runtime_runs_open() {
        assert!(matches!(
            open_fixture("item", "choice/single-selection/item.xml"),
            Ok(OpenSession::Item { .. })
        ));
        assert!(matches!(
            open_fixture("test", "submission/individual/test.xml"),
            Ok(OpenSession::Test { .. })
        ));
    }

    #[test]
    fn a_test_whose_items_lie_in_a_directory_of_its_package_opens() {
        let test = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/planets/test.xml");
        assert!(matches!(
            open(&serde_json::json!({
                "subject": { "test": test.to_string_lossy() },
                "session": { "at": "2026-01-05T09:00:00Z", "seed": 1 },
            })),
            Ok((OpenSession::Test { .. }, _))
        ));
    }
}
