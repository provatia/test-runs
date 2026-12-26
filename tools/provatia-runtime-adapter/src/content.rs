//! The content of a session, read from the documents beside the one that a
//! fixture names, as from the files of a package.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::error::Error;
use std::fmt::Display;
use std::path::Path;
use std::sync::Arc;
use std::{fs, iter};

use bytes::Bytes;
use provatia_qti::xml::{self, Element};
use provatia_qti::{
    AssessmentItem, AssessmentItemRef, AssessmentSection, AssessmentSectionRef, AssessmentTest,
    Identifier, ResponseProcessing,
};
use provatia_qti_package::{
    Limits, PackagePath, PackagedFile, package_path, resolve_href, resolve_inclusions,
};
use provatia_qti_runtime::{ImageFile, ItemContent, TestContent, TestContentError, image_files};

use crate::Refusal;

type Files = BTreeMap<PackagePath, PackagedFile>;

/// The content of the item at `path`.
///
/// # Errors
///
/// When its document, or one that it names, does not read, or the runtime
/// does not run the item.
pub(crate) fn item_content(path: &Path) -> Result<ItemContent, Refusal> {
    let (files, name) = beside(path)?;
    item(&files, &name)
}

/// The content of the test at `path`, with the section documents and the
/// items that it names, and the sections of these documents by the
/// identifiers of the references to them.
pub(crate) fn test_content(
    path: &Path,
) -> Result<(TestContent, BTreeMap<Identifier, AssessmentSection>), Refusal> {
    let (files, name) = beside(path)?;
    let tree = tree(&files, &name)?;
    let read = |sections: &BTreeMap<String, AssessmentSection>| {
        AssessmentTest::read_tree_with_sections(&tree, |referrer, href| {
            let path = resolve_href(referrer.unwrap_or(&name), href)?;
            let (path, section) = sections.get_key_value(path.as_str())?;
            Some((path.as_str(), section))
        })
        .map_err(at(&name))
    };
    // The test read alone names the section documents that it reads with.
    let sections = section_documents(&files, &name, &read(&BTreeMap::new())?)?;
    let test = read(&sections)?;
    let mut included = BTreeMap::new();
    let mut items = BTreeMap::new();
    let of_test = (&name, test.section_refs(), test.item_refs().collect());
    let of_sections = sections
        .iter()
        .map(|(path, section)| (path, section.section_refs(), section.item_refs()));
    for (referrer, section_refs, item_refs) in iter::once(of_test).chain(of_sections) {
        for AssessmentSectionRef {
            identifier, href, ..
        } in section_refs
        {
            let section = &sections[&resolved(referrer, href)?];
            included.insert(identifier.clone(), section.clone());
        }
        for AssessmentItemRef {
            identifier, href, ..
        } in item_refs
        {
            let item = item(&files, &resolved(referrer, href)?)?;
            items.insert(identifier.clone(), Arc::new(item));
        }
    }
    let content = TestContent::with_items(test, &included, items).map_err(|error| match error {
        TestContentError::NoItems => Refusal::Rejected,
        TestContentError::Unsupported(unsupported) => Refusal::Pending(with_causes(&unsupported)),
        error => error.to_string().into(),
    })?;
    Ok((content, included))
}

/// The section documents that `test`, the document `name` of `files`, names
/// and those that these name, by their paths.
fn section_documents(
    files: &Files,
    name: &str,
    test: &AssessmentTest,
) -> Result<BTreeMap<String, AssessmentSection>, Refusal> {
    let mut sections = BTreeMap::new();
    let named = |referrer: &str, section_refs: Vec<&AssessmentSectionRef>| {
        let paths = section_refs
            .iter()
            .map(|section_ref| resolved(referrer, &section_ref.href));
        paths.collect::<Result<Vec<_>, _>>()
    };
    let mut pending = named(name, test.section_refs())?;
    while let Some(path) = pending.pop() {
        if let Entry::Vacant(place) = sections.entry(path) {
            let path = place.key();
            let section = AssessmentSection::read_tree(&tree(files, path)?).map_err(at(path))?;
            pending.extend(named(path, section.section_refs())?);
            place.insert(section);
        }
    }
    Ok(sections)
}

/// The content of the item at `path` of `files`, with the images that it
/// names, and the rules of its response processing's template where a file
/// holds them. A fixture whose session needs no image may leave out its file.
fn item(files: &Files, path: &str) -> Result<ItemContent, Refusal> {
    let mut item = AssessmentItem::read_tree(&tree(files, path)?).map_err(at(path))?;
    if let Some(processing) = &mut item.response_processing
        && processing.used_template().is_some()
        && processing.standard_template().is_none()
        && let Some(location) = processing.template_location.take()
    {
        let location = resolved(path, &location)?;
        let template = tree(files, &location)?;
        let template = ResponseProcessing::read_tree(&template).map_err(at(&location))?;
        processing.template = None;
        processing.rules = template.rules;
    }
    let images = image_files(&item).into_iter().filter_map(|href| {
        let file = files.get(resolve_href(path, href)?.as_str())?;
        Some((href.to_owned(), ImageFile::identify(&file.bytes())?))
    });
    let images = images.collect();
    ItemContent::with_images(item, &images)
        .map_err(|unsupported| Refusal::Pending(with_causes(&unsupported)))
}

/// The document at `path` of `files`, with what it includes.
fn tree(files: &Files, path: &str) -> Result<Element, Refusal> {
    let (path, file) = files
        .get_key_value(path)
        .ok_or_else(|| format!("{path}: no such file"))?;
    let bytes = file.bytes();
    let text = std::str::from_utf8(&bytes).map_err(at(path))?;
    let mut tree = xml::parse(text).map_err(at(path))?;
    resolve_inclusions(&mut tree, path, files, Limits::default()).map_err(at(path))?;
    Ok(tree)
}

/// The path that `href`, in the document at `referrer`, names.
fn resolved(referrer: &str, href: &str) -> Result<String, Refusal> {
    let path = resolve_href(referrer, href);
    let path = path.ok_or_else(|| format!("{referrer}: {href} names no file beside it"))?;
    Ok(path.as_str().to_owned())
}

/// The files beside the document at `path` and below them, by their paths
/// from there, and the document's.
fn beside(path: &Path) -> Result<(Files, String), Refusal> {
    let mut files = Files::new();
    let (directory, name) = path
        .parent()
        .zip(path.file_name())
        .ok_or_else(|| format!("{} names no document", path.display()))?;
    collect(directory, "", &mut files)?;
    Ok((files, name.to_string_lossy().into_owned()))
}

/// Adds to `files` each file below `directory`, whose path begins with
/// `prefix`.
fn collect(directory: &Path, prefix: &str, files: &mut Files) -> Result<(), Refusal> {
    let unread = || at(directory.display());
    for entry in fs::read_dir(directory).map_err(unread())? {
        let entry = entry.map_err(unread())?;
        let path = entry.path();
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            collect(&path, &format!("{name}/"), files)?;
        } else {
            let bytes = Bytes::from(fs::read(&path).map_err(at(path.display()))?);
            let packaged = package_path(&name).ok_or_else(|| format!("{name} is no path"))?;
            files.insert(packaged, bytes.into());
        }
    }
    Ok(())
}

/// That what is at `place` failed, and how.
pub(crate) fn at<E: Display>(place: impl Display) -> impl Fn(E) -> Refusal {
    move |error| Refusal::Error(format!("{place}: {error}"))
}

/// The text of `error`, then that of each of its causes, which an error
/// leaves out of its own.
fn with_causes(error: &(dyn Error + 'static)) -> String {
    let errors = iter::successors(Some(error), |&error| error.source());
    let texts: Vec<_> = errors.map(ToString::to_string).collect();
    texts.join(": ")
}
