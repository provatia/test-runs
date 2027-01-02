//! Moving a document to where the files beside it stand elsewhere: naming
//! the documents its references mean, and telling whether it names others.

use std::ops::Range;

use provatia_qti::xml::{self, Attribute, Element, Node};
use provatia_qti::{
    CappedList, Diagnostic, DocumentError, Identifier, Position, rewrite_file_references,
};

use super::text_offsets::TextOffsets;
use super::xml_base::based;
use crate::path::{Base, PackagePath};

/// `text`, that of the document at `path`, each of whose item, section, and
/// stimulus references names the path that `moved` gives for its
/// identifier and the path it names, where it gives one. The rest of the text
/// is unchanged.
///
/// ```
/// use provatia_qti_package::{name_moved_documents, package_path};
///
/// let path = |name| package_path(name).expect("a package path");
/// let section = r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///     identifier="S" title="Planets" visible="true">
///   <qti-assessment-item-ref identifier="I1" href='../items/mars.xml'/>
///   <qti-assessment-item-ref identifier="I2" href="../items/venus.xml"/>
/// </qti-assessment-section>"#;
/// let renamed = name_moved_documents(section, &path("sets/s.xml"), |identifier, named| {
///     assert!(["items/mars.xml", "items/venus.xml"].contains(&named.as_str()));
///     (identifier == "I1").then(|| path("planets/red planet.xml"))
/// })?;
/// assert_eq!(
///     renamed,
///     section.replace("../items/mars.xml", "../planets/red%20planet.xml")
/// );
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
///
/// # Errors
///
/// Returns why the text is not a document [`xml::parse`] reads, or that the
/// value of an `href` to change is not where the attribute stands.
pub fn name_moved_documents(
    text: &str,
    path: &PackagePath,
    mut moved: impl FnMut(&str, &PackagePath) -> Option<PackagePath>,
) -> Result<String, DocumentError> {
    let root = xml::parse(text)?;
    let directory = Base::of(path);
    let mut renamed = Vec::new();
    collect_moved(&root, Some(&directory), &mut moved, &mut renamed);
    let offsets = TextOffsets::new(text);
    let mut written = String::with_capacity(text.len());
    let mut copied = 0;
    for (href, base, target) in renamed {
        let Some(value) = value_of(text, &offsets, href) else {
            let detail = "the value of this href is not where the attribute stands";
            return Err(misplaced(href.position, detail));
        };
        written.push_str(&text[copied..value.start]);
        push_escaped(&mut written, &base.href_to(&target));
        copied = value.end;
    }
    written.push_str(&text[copied..]);
    Ok(written)
}

/// `text`, that of a QTI document, whose root element declares `identifier` in
/// the place of its own identifier. The rest of the text is unchanged.
///
/// ```
/// use provatia_qti::Identifier;
/// use provatia_qti_package::identify_document;
///
/// let stimulus = r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///     title="Mars" identifier = ' text1 '/>"#;
/// assert_eq!(
///     identify_document(stimulus, &Identifier::from_static("B-text1"))?,
///     stimulus.replace(" text1 ", "B-text1")
/// );
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
///
/// # Errors
///
/// Returns why the text is not a document [`xml::parse`] reads, or that its
/// root element declares no identifier.
pub fn identify_document(text: &str, identifier: &Identifier) -> Result<String, DocumentError> {
    let root = xml::parse(text)?;
    let declared = root.attribute(None, "identifier");
    let value = declared.and_then(|declared| value_of(text, &TextOffsets::new(text), declared));
    let Some(value) = value else {
        return Err(misplaced(
            root.position,
            "the document declares no identifier",
        ));
    };
    let mut written = text.to_owned();
    written.replace_range(value, identifier.as_str());
    Ok(written)
}

/// Whether `text`, that of the document at `path`, names a file of its package
/// other than the documents it refers to: one that its content loads, or the
/// settings, the usage data, or the metadata of an adaptive section.
///
/// ```
/// use provatia_qti_package::{names_other_files, package_path};
///
/// let path = package_path("test.xml").expect("a package path");
/// let test = |rubric: &str| {
///     format!(
///         r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
///   <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
///     <qti-assessment-section identifier="S" title="Planets" visible="true">{rubric}
///       <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
///     </qti-assessment-section>
///   </qti-test-part>
/// </qti-assessment-test>"#
///     )
/// };
/// assert!(!names_other_files(&test(""), &path)?);
/// let rubric = r#"<qti-rubric-block view="candidate"><img src="orbits.png" alt="Orbits"/></qti-rubric-block>"#;
/// assert!(names_other_files(&test(rubric), &path)?);
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
///
/// # Errors
///
/// Returns why the text is not a document [`xml::parse`] reads.
pub fn names_other_files(text: &str, path: &PackagePath) -> Result<bool, DocumentError> {
    let mut root = xml::parse(text)?;
    Ok(names_file(&mut root, Some(&Base::of(path))))
}

/// Whether `element`, whose parent's base is `base`, or an element inside it
/// names a file of the package other than by a reference to an item, a
/// section, or a stimulus. No name is changed.
fn names_file(element: &mut Element, base: Option<&Base>) -> bool {
    let base = based(element, base.cloned());
    let mut names = false;
    if !is_reference(element) {
        rewrite_file_references(element, |href| {
            names |= base
                .as_ref()
                .is_some_and(|base| base.resolve(href).is_some());
            href.to_owned()
        });
    }
    names
        || element.content.iter_mut().any(|node| match node {
            Node::Element(child) => names_file(child, base.as_ref()),
            Node::Text { .. } => false,
        })
}

/// Whether `element` refers to an item, a section, or a stimulus.
fn is_reference(element: &Element) -> bool {
    [
        "qti-assessment-item-ref",
        "qti-assessment-section-ref",
        "qti-assessment-stimulus-ref",
    ]
    .contains(&element.name.local.as_str())
}

/// Appends `reference`, in which [`Base::href_to`] encodes each `<` and `"`,
/// to `written` as the value of an attribute between quotes of either kind.
fn push_escaped(written: &mut String, reference: &str) {
    for character in reference.chars() {
        match character {
            '&' => written.push_str("&amp;"),
            '\'' => written.push_str("&apos;"),
            other => written.push(other),
        }
    }
}

/// Appends to `renamed` the `href` of each item, section, and stimulus
/// reference of `element`, whose parent's base is `base`, that `moved` gives
/// another path, with the base it resolves against and that path, in document
/// order.
fn collect_moved<'e>(
    element: &'e Element,
    base: Option<&Base>,
    moved: &mut impl FnMut(&str, &PackagePath) -> Option<PackagePath>,
    renamed: &mut Vec<(&'e Attribute, Base, PackagePath)>,
) {
    let base = based(element, base.cloned());
    if is_reference(element)
        && let Some(base) = &base
        && let Some(href) = element.attribute(None, "href")
        && let Some(named) = base.resolve(&href.value)
        && let identifier = element.attribute(None, "identifier")
        && let Some(target) = moved(identifier.map_or("", |own| own.value.trim()), &named)
    {
        renamed.push((href, base.clone(), target));
    }
    for child in element.elements() {
        collect_moved(child, base.as_ref(), moved, renamed);
    }
}

/// The rejection of a text for `detail`, at `position`.
fn misplaced(position: Position, detail: &str) -> DocumentError {
    let mut diagnostics = CappedList::new(1);
    diagnostics.push(Diagnostic::new(position, detail));
    DocumentError::new(diagnostics)
}

/// Where `text`, whose positions `offsets` finds, holds the value of
/// `attribute`, without its quotes.
fn value_of(text: &str, offsets: &TextOffsets<'_>, attribute: &Attribute) -> Option<Range<usize>> {
    let name = offsets.of(attribute.position)?;
    let after = text[name..].strip_prefix(attribute.qualified.as_str())?;
    let quoted = after.trim_start().strip_prefix('=')?.trim_start();
    let quote = quoted
        .chars()
        .next()
        .filter(|quote| "\"'".contains(*quote))?;
    let start = text.len() - quoted.len() + 1;
    Some(start..start + text[start..].find(quote)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::package_path;

    fn path(name: &str) -> PackagePath {
        package_path(name).expect("a package path")
    }

    #[test]
    fn references_are_named_wherever_they_stand_and_the_rest_is_kept() {
        let text = "\u{FEFF}<?xml version=\"1.0\"?>\r\n<!-- href=\"b.xml\" é --><q:s xmlns:q=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\">\r\n\
            é<q:qti-assessment-stimulus-ref identifier='b.xml' href = 'b.xml'/><q:qti-assessment-section-ref\n href=\"&#98;.xml\"/>\
            <q:d xml:base=\"far/\"><q:qti-assessment-item-ref href=\"../b.xml\"/><q:qti-assessment-item-ref href=\"b.xml\"/>\
            <q:qti-assessment-item-ref identifier=\" I1 \" href=\"b.xml\"/></q:d>\
            <q:a href=\"b.xml\"/></q:s>";
        let moved = |identifier: &str, named: &PackagePath| {
            (*named == path("a/b.xml") || identifier == "I1").then(|| path("c/d'&\"<.xml"))
        };
        let renamed = name_moved_documents(text, &path("a/s.xml"), moved).expect("it is read");
        let expected = text
            .replacen("href = 'b.xml'", "href = '../c/d&apos;&amp;%22%3C.xml'", 1)
            .replacen("&#98;.xml", "../c/d&apos;&amp;%22%3C.xml", 1)
            .replacen("\"../b.xml\"", "\"../../c/d&apos;&amp;%22%3C.xml\"", 1)
            .replacen(
                "\" I1 \" href=\"b.xml\"",
                "\" I1 \" href=\"../../c/d&apos;&amp;%22%3C.xml\"",
                1,
            );
        assert_eq!(renamed, expected);
    }

    #[test]
    fn a_file_is_named_by_content_or_an_adaptive_section_of_the_package() {
        let names = |held: &str| {
            let text = format!(
                "<t xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\">\
                 <qti-assessment-item-ref href=\"b.xml\"/><qti-assessment-section-ref href=\"c.xml\"/>{held}</t>"
            );
            names_other_files(&text, &path("a/t.xml")).expect("it is read")
        };
        for held in [
            "",
            "<img src=\"https://example.org/orbits.png\"/>",
            "<qti-adaptive-selection><qti-adaptive-engine-ref href=\"https://example.org/cat\"/></qti-adaptive-selection>",
        ] {
            assert!(!names(held), "{held}");
        }
        for held in [
            "<p><img src=\"orbits.png\"/></p>",
            "<qti-stylesheet href=\"../planets.css\"/>",
            "<qti-adaptive-selection><qti-adaptive-settings-ref href=\"cat.json\"/></qti-adaptive-selection>",
        ] {
            assert!(names(held), "{held}");
        }
    }
}
