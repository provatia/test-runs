//! The `xml:base`s of a QTI document, through which the references that
//! its content holds name their files, as "Base of the references in
//! content" in `qti/content-packages` requires.

use provatia_qti::xml::{self, Element, Node};
use provatia_qti::{excerpt, rewrite_file_references};

use crate::path::{self, Base, PackagePath};
use crate::rejection::{Found, PackageError, PackageFailure, Rejections};

/// Rewrites each reference to a file that an element of `root`, the tree of
/// the document at `path`, holds under an `xml:base`, to name that file from
/// the document, as [`Package::read`] does for a packaged document, and
/// empties each `xml:base`, so that none applies twice.
///
/// [`Package::read`]: crate::Package::read
///
/// # Errors
///
/// Returns each reference that names no path of a package, as under an
/// `xml:base` that names no directory of one.
pub fn resolve_bases(root: &mut Element, path: &PackagePath) -> Result<(), PackageError> {
    let mut rejections = Rejections::new();
    if resolve(root, path, &mut rejections) {
        Ok(())
    } else {
        Err(rejections.into())
    }
}

/// Does what [`resolve_bases`] does, recording in `rejections` each reference
/// that names no path of the package. Returns whether each names one.
pub(super) fn resolve(root: &mut Element, path: &PackagePath, rejections: &mut Rejections) -> bool {
    let mut resolved = true;
    let directory = Base::of(path);
    enter(root, Some(directory.clone()), &directory, &mut |href| {
        let failure = PackageFailure::UnresolvedAsset {
            href,
            found: Found::Nothing,
        };
        rejections.push(Some(path.as_str()), failure);
        resolved = false;
    });
    resolved
}

/// Resolves the references of `element`, whose parent's base is `base`, and
/// of the elements inside it, in a document of the directory `directory`,
/// giving `unresolved` each that names no package path. An absolute URL is
/// kept.
fn enter(
    element: &mut Element,
    base: Option<Base>,
    directory: &Base,
    unresolved: &mut impl FnMut(String),
) {
    let base = based(element, base);
    for attribute in &mut element.attributes {
        if attribute.name.is(Some(xml::XML), "base") {
            attribute.value.clear();
        }
    }
    if base.as_ref() != Some(directory) {
        rewrite_file_references(element, |reference| {
            if path::is_absolute_url(reference) {
                return reference.to_owned();
            }
            let Some(target) = base.as_ref().and_then(|base| base.resolve(reference)) else {
                unresolved(excerpt(reference));
                return reference.to_owned();
            };
            let suffix = reference
                .find(['?', '#'])
                .and_then(|at| reference.get(at..))
                .unwrap_or_default();
            format!("{}{suffix}", directory.href_to(&target))
        });
    }
    for node in &mut element.content {
        if let Node::Element(child) = node {
            enter(child, base.clone(), directory, unresolved);
        }
    }
}

/// The base URI of `element`: `base`, or what its `xml:base` names against
/// `base`, `None` when that is no directory of the package.
pub(super) fn based(element: &Element, base: Option<Base>) -> Option<Base> {
    match element.attribute(Some(xml::XML), "base") {
        Some(xml_base) => base?.with_xml_base(&xml_base.value),
        None => base,
    }
}
