use std::collections::BTreeMap;
use std::fmt::Write;

use bytes::Bytes;
use provatia_qti::{AssessmentItem, AssessmentTest, IncludeParse, xml};
use provatia_qti_package::{
    Limits, Package, PackagePath, PackagedFile, included_files, package_path, resolve_inclusions,
};

use crate::support::{self, QTI};

/// The manifest of a package of the item `item.xml`, whose resource also
/// declares the files `item_files`, and of a fragment resource that
/// declares `fragments`.
fn manifest(item_files: &[&str], fragments: &[&str]) -> String {
    let files = |paths: &[&str]| -> String {
        paths.iter().fold(String::new(), |mut files, path| {
            write!(files, r#"<file href="{path}"/>"#).expect("writing to a string succeeds");
            files
        })
    };
    let fragment = if fragments.is_empty() {
        String::new()
    } else {
        format!(
            r#"<resource identifier="fragments" type="imsqti_fragment_xmlv3p0">{}</resource>"#,
            files(fragments)
        )
    };
    support::manifest(&format!(
        r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/>{}</resource>{fragment}"#,
        files(item_files)
    ))
}

/// The item that the body `body` makes, as read on its own.
fn item(body: &str) -> AssessmentItem {
    AssessmentItem::read(&support::item("rtest01", "", body, "")).expect("the item reads")
}

/// The rejections of a package of `files`, each a path and its text, read
/// with `limits`.
fn rejections(files: &[(&str, &str)], limits: Limits) -> Vec<String> {
    support::rejections(&support::text_archive(files), limits)
}

/// A fragment whose root is a `div` holding a hottext interaction bound to
/// `RESPONSE`.
fn hottext_fragment() -> String {
    format!(
        r#"<div {QTI}><qti-hottext-interaction response-identifier="RESPONSE"><p>Mars is the <qti-hottext identifier="A">red</qti-hottext> planet.</p></qti-hottext-interaction></div>"#
    )
}

/// qti/content-packages#Item body fragment
#[test]
fn an_inclusion_is_replaced_by_the_root_of_the_fragment_it_names() {
    let fragment = hottext_fragment();
    let body = r#"    <xi:include href="rtest01-fragment.xml" parse="xml"/>"#;
    let package = support::read(&[
        ("imsmanifest.xml", &manifest(&[], &["rtest01-fragment.xml"])),
        ("item.xml", &support::item("rtest01", "", body, "")),
        ("rtest01-fragment.xml", &fragment),
    ]);
    assert_eq!(package.item("item.xml"), Some(item(&fragment)));
}

/// qti/content-packages#Text fragment
#[test]
fn a_text_inclusion_is_replaced_by_the_text_of_its_file() {
    let body = r#"    <p><xi:include href="name.txt" parse="text"/></p>"#;
    let package = support::read(&[
        ("imsmanifest.xml", &manifest(&["name.txt"], &[])),
        ("item.xml", &support::item("rtest01", "", body, "")),
        ("name.txt", "Ada Lovelace"),
    ]);
    assert_eq!(
        package.item("item.xml"),
        Some(item("    <p>Ada Lovelace</p>"))
    );
}

/// qti/content-packages#Fragment that states no language
#[test]
fn a_fragment_without_a_language_takes_that_of_where_it_stands() {
    let around = |included: &str| format!(r#"    <div xml:lang="fr">{included}</div>"#);
    let fragment =
        r#"<p xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">Mars a deux lunes</p>"#;
    let including = around(r#"<xi:include href="moons.xml"/>"#);
    let package = support::read(&[
        ("imsmanifest.xml", &manifest(&[], &["moons.xml"])),
        ("item.xml", &support::item("rtest01", "", &including, "")),
        ("moons.xml", fragment),
    ]);
    assert_eq!(package.item("item.xml"), Some(item(&around(fragment))));
}

/// qti/content-packages#Files that begin with a byte order mark
#[test]
fn a_byte_order_mark_is_no_part_of_a_document_or_of_a_text_it_includes() {
    let body = r#"    <p><xi:include href="name.txt" parse="text"/></p>"#;
    let marked = |text: &str| format!("\u{feff}{text}");
    let package = support::read(&[
        ("imsmanifest.xml", &marked(&manifest(&["name.txt"], &[]))),
        ("item.xml", &marked(&support::item("rtest01", "", body, ""))),
        ("name.txt", &marked("Ada Lovelace")),
    ]);
    assert_eq!(
        package.item("item.xml"),
        Some(item("    <p>Ada Lovelace</p>"))
    );
}

/// qti/content-packages#Document that declares another encoding
#[test]
fn a_document_that_declares_another_encoding_is_rejected() {
    let item = support::item("rtest01", "", "    <p>Café</p>", "");
    let archive = support::text_archive(&[
        ("imsmanifest.xml", &manifest(&[], &[])),
        (
            "item.xml",
            &format!(r#"<?xml version="1.0" encoding="ISO-8859-1"?>{item}"#),
        ),
    ]);
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        [
            "item.xml: 1:1: the document declares the encoding ISO-8859-1; save it as UTF-8, and declare that or none"
        ]
    );
}

/// qti/content-packages#Document in another encoding
#[test]
fn a_file_that_is_not_utf_8_is_rejected() {
    let body = r#"    <p><xi:include href="name.txt" parse="text"/></p>"#;
    let files = [
        ("imsmanifest.xml", manifest(&["name.txt"], &[])),
        ("item.xml", support::item("rtest01", "", body, "")),
        ("name.txt", "Ada Lovelace".to_owned()),
    ];
    for (encoded, _) in &files {
        let files: Vec<(String, Vec<u8>)> = files
            .iter()
            .map(|(path, text)| {
                let bytes = if path == encoded {
                    "\u{feff}"
                        .encode_utf16()
                        .chain(text.encode_utf16())
                        .flat_map(u16::to_le_bytes)
                        .collect()
                } else {
                    text.clone().into_bytes()
                };
                ((*path).to_owned(), bytes)
            })
            .collect();
        assert_eq!(
            support::rejections(&support::archive(&files), Limits::default()),
            [format!("{encoded}: the file is not UTF-8")]
        );
    }
}

/// qti/content-packages#Fallback content
#[test]
fn an_inclusion_of_an_absent_file_is_replaced_by_its_fallback() {
    // An element of another namespace is passed over (XInclude 1.0, section
    // 3.1).
    let body = r#"    <xi:include href="missing.xml"><p>Mars</p><xi:fallback><p>No passage</p></xi:fallback></xi:include>"#;
    let package = support::read(&[
        ("imsmanifest.xml", &manifest(&[], &[])),
        ("item.xml", &support::item("rtest01", "", body, "")),
    ]);
    assert_eq!(
        package.item("item.xml"),
        Some(item("    <p>No passage</p>"))
    );
}

#[test]
fn the_content_of_a_fallback_resolves_through_the_xml_base_of_its_inclusion() {
    let fragment = hottext_fragment();
    let body = r#"    <xi:include href="absent.xml" xml:base="fragments/"><xi:fallback><xi:include href="passage.xml"/></xi:fallback></xi:include>"#;
    let package = support::read(&[
        (
            "imsmanifest.xml",
            &manifest(&[], &["fragments/passage.xml"]),
        ),
        ("item.xml", &support::item("rtest01", "", body, "")),
        ("fragments/passage.xml", &fragment),
    ]);
    assert_eq!(package.item("item.xml"), Some(item(&fragment)));
}

/// qti/content-packages#Fragment absent from the package
#[test]
fn an_inclusion_of_an_absent_file_without_a_fallback_is_rejected_where_it_is() {
    let body = r#"    <xi:include href="missing.xml"/>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&[], &[])),
                ("item.xml", &support::item("rtest01", "", body, "")),
            ],
            Limits::default()
        ),
        [
            "item.xml: 6:5: xi:include names missing.xml, which no fragment resource or the including resource declares, and holds no xi:fallback"
        ]
    );
}

#[test]
fn a_file_declared_by_another_kind_of_resource_is_not_a_fragment() {
    let resources = format!(
        r#"{}<resource identifier="image" type="webcontent" href="passage.xml"><file href="passage.xml"/></resource>"#,
        "<resource identifier=\"item\" type=\"imsqti_item_xmlv3p0\" href=\"item.xml\"><file href=\"item.xml\"/></resource>"
    );
    let body = r#"    <xi:include href="passage.xml"/>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &support::manifest(&resources)),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("passage.xml", &hottext_fragment()),
            ],
            Limits::default()
        ),
        [
            "item.xml: 6:5: xi:include names passage.xml, which no fragment resource or the including resource declares, and holds no xi:fallback"
        ]
    );
}

/// qti/content-packages#Pointer into a fragment
#[test]
fn an_inclusion_with_a_pointer_is_rejected_where_it_is() {
    let body = r#"    <xi:include href="passages.xml" xpointer="p2"/>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&[], &["passages.xml"])),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("passages.xml", &hottext_fragment()),
            ],
            Limits::default()
        ),
        ["item.xml: 6:5: xi:include carries an xpointer; only whole files are included"]
    );
}

/// qti/content-packages#Fragment that includes itself
#[test]
fn a_fragment_that_includes_itself_is_rejected_where_the_chain_closes() {
    let fragment = |href: &str| {
        format!(
            "<div {QTI} xmlns:xi=\"http://www.w3.org/2001/XInclude\">\n  <xi:include href=\"{href}\"/>\n</div>"
        )
    };
    let body = r#"    <xi:include href="a.xml"/>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&[], &["a.xml", "b.xml"])),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("a.xml", &fragment("b.xml")),
                ("b.xml", &fragment("a.xml")),
            ],
            Limits::default()
        ),
        [
            "b.xml: 2:3: xi:include includes a.xml, which the inclusions leading to it include already"
        ]
    );
}

/// qti/content-packages#Chain of inclusions deeper than the depth limit
#[test]
fn a_chain_of_fragments_that_are_inclusions_deeper_than_the_depth_limit_is_rejected() {
    let count = 150;
    let names: Vec<String> = (0..count).map(|index| format!("f{index}.xml")).collect();
    let fragments: Vec<String> = (0..count)
        .map(|index| {
            format!(
                r#"<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="f{}.xml"/>"#,
                index + 1
            )
        })
        .collect();
    let declared: Vec<&str> = names.iter().map(String::as_str).collect();
    let manifest = manifest(&[], &declared);
    let item = support::item("rtest01", "", r#"    <xi:include href="f0.xml"/>"#, "");
    let mut files = vec![
        ("imsmanifest.xml", manifest.as_str()),
        ("item.xml", item.as_str()),
    ];
    files.extend(
        declared
            .iter()
            .copied()
            .zip(fragments.iter().map(String::as_str)),
    );
    assert_eq!(
        rejections(&files, Limits::default()),
        [
            "item.xml: 6:5: the inclusions nest the document's elements or one another deeper than 100"
        ]
    );
}

/// qti/content-packages#Second fallback
#[test]
fn an_inclusion_with_a_second_fallback_is_rejected_where_it_is() {
    let body = r#"    <xi:include href="missing.xml"><xi:fallback><p>A</p></xi:fallback><xi:fallback><p>B</p></xi:fallback></xi:include>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&[], &[])),
                ("item.xml", &support::item("rtest01", "", body, "")),
            ],
            Limits::default()
        ),
        ["item.xml: 6:5: xi:include holds more than one xi:fallback"]
    );
}

#[test]
fn the_fatal_errors_of_xinclude_elements_are_rejected_where_they_are() {
    let cases = [
        (
            r#"    <xi:include href="a.xml"><xi:include href="b.xml"/></xi:include>"#,
            "item.xml: 6:5: xi:include holds an XInclude element other than xi:fallback",
        ),
        (
            "    <div><xi:fallback><p>A</p></xi:fallback></div>",
            "item.xml: 6:10: xi:fallback stands outside xi:include",
        ),
        (
            "    <xi:include/>",
            "item.xml: 6:5: xi:include includes as XML and names no file in its href",
        ),
        (
            r#"    <xi:include href=""/>"#,
            "item.xml: 6:5: xi:include includes as XML and names no file in its href",
        ),
    ];
    for (body, expected) in cases {
        assert_eq!(
            rejections(
                &[
                    ("imsmanifest.xml", &manifest(&[], &[])),
                    ("item.xml", &support::item("rtest01", "", body, "")),
                ],
                Limits::default()
            ),
            [expected],
            "{body}"
        );
    }
}

/// qti/content-packages#Fragment written back
#[test]
fn a_package_is_written_with_its_inclusions_and_fragments_as_read() {
    let fragment = hottext_fragment();
    let item = support::item(
        "rtest01",
        "",
        r#"    <xi:include href="rtest01-fragment.xml" parse="xml"/>"#,
        "",
    );
    let package = support::read(&[
        ("imsmanifest.xml", &manifest(&[], &["rtest01-fragment.xml"])),
        ("item.xml", &item),
        ("rtest01-fragment.xml", &fragment),
    ]);
    let written =
        Package::read(&package.write(), Limits::default()).expect("the written package reads");
    assert_eq!(
        written.file("item.xml").map(PackagedFile::bytes),
        Some(Bytes::from(item)),
        "the item holds its inclusion as read"
    );
    assert_eq!(
        written
            .file("rtest01-fragment.xml")
            .map(PackagedFile::bytes),
        Some(Bytes::from(fragment))
    );
    assert_eq!(written.items(), package.items());
}

#[test]
fn an_inclusion_parsed_as_neither_xml_nor_text_is_rejected() {
    let body = r#"    <xi:include href="passage.xml" parse="html"/>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&[], &["passage.xml"])),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("passage.xml", &hottext_fragment()),
            ],
            Limits::default()
        ),
        ["item.xml: 6:5: attribute parse of xi:include is \"html\"; expected xml or text"]
    );
}

#[test]
fn included_content_is_checked_at_the_inclusion_that_leads_to_it() {
    let cases = [
        (
            r#"<qti-hottext-interaction response-identifier="ANSWER"><p><qti-hottext identifier="A">red</qti-hottext></p></qti-hottext-interaction>"#,
            "item.xml: 6:5: qti-hottext-interaction is bound to ANSWER, which no qti-response-declaration declares",
        ),
        (
            r#"<p dir="up">Mars</p>"#,
            "item.xml: 6:5: attribute dir of p is \"up\"; expected one of ltr, rtl, or auto",
        ),
    ];
    for (content, expected) in cases {
        let body = r#"    <xi:include href="passage.xml"/>"#;
        assert_eq!(
            rejections(
                &[
                    ("imsmanifest.xml", &manifest(&[], &["passage.xml"])),
                    ("item.xml", &support::item("rtest01", "", body, "")),
                    ("passage.xml", &format!("<div {QTI}>\n{content}</div>")),
                ],
                Limits::default()
            ),
            [expected]
        );
    }
}

#[test]
fn a_document_that_includes_itself_as_text_holds_its_own_text() {
    let body = r#"    <p><xi:include parse="text"/></p>"#;
    let text = support::item("rtest01", "", body, "");
    let package = support::read(&[
        ("imsmanifest.xml", &manifest(&[], &[])),
        ("item.xml", &text),
    ]);
    let escaped = text.replace('&', "&amp;").replace('<', "&lt;");
    assert_eq!(
        package.item("item.xml"),
        Some(item(&format!("    <p>{escaped}</p>")))
    );
}

#[test]
fn inclusions_that_expand_a_document_beyond_the_limit_on_one_file_are_rejected() {
    let fragment = format!("<p {QTI}>{}</p>", "Mars ".repeat(60));
    let body = (0..4)
        .map(|_| r#"    <xi:include href="passage.xml"/>"#)
        .collect::<Vec<_>>()
        .join("\n");
    let manifest = manifest(&[], &["passage.xml"]);
    let item = support::item("rtest01", "", &body, "");
    let files = [
        ("imsmanifest.xml", manifest.as_str()),
        ("item.xml", &item),
        ("passage.xml", &fragment),
    ];
    let included = 4 * u64::try_from(fragment.len()).expect("a length fits in 64 bits");
    let limits = |file_bytes| Limits {
        file_bytes,
        ..Limits::default()
    };
    Package::read(&support::text_archive(&files), limits(included))
        .expect("the document is within the limit");
    assert_eq!(
        rejections(&files, limits(included - 1)),
        [format!(
            "item.xml: 9:5: the inclusions expand the document beyond the limit of {} bytes for one file",
            included - 1
        )]
    );
}

#[test]
fn inclusions_that_expand_the_package_beyond_its_limit_are_rejected() {
    let fragment = format!("<p {QTI}>{}</p>", "Mars ".repeat(800));
    let resources = r#"<resource identifier="a" type="imsqti_item_xmlv3p0" href="a.xml"><file href="a.xml"/></resource>
<resource identifier="b" type="imsqti_item_xmlv3p0" href="b.xml"><file href="b.xml"/></resource>
<resource identifier="fragments" type="imsqti_fragment_xmlv3p0"><file href="passage.xml"/></resource>"#;
    let body = r#"    <xi:include href="passage.xml"/>"#;
    let files = [
        ("imsmanifest.xml", support::manifest(resources)),
        ("a.xml", support::item("a", "", body, "")),
        ("b.xml", support::item("b", "", body, "")),
        ("passage.xml", fragment.clone()),
    ];
    let unpacked: usize = files.iter().map(|(_, text)| text.len()).sum();
    // Room for one inclusion of the fragment, and not for a second, so
    // that each document stays within the limit on one file while the
    // package passes its own.
    let limits = Limits {
        package_bytes: u64::try_from(unpacked + fragment.len() + fragment.len() / 2)
            .expect("the size fits"),
        ..Limits::default()
    };
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect();
    assert_eq!(
        rejections(&files, limits),
        [format!(
            "b.xml: 6:5: the inclusions expand the package beyond the limit of {} bytes for a package",
            limits.package_bytes
        )]
    );
}

#[test]
fn an_inclusion_whose_href_holds_a_fragment_identifier_is_rejected() {
    let body = r#"    <xi:include href="passage.xml#p2"/>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&[], &["passage.xml"])),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("passage.xml", &hottext_fragment()),
            ],
            Limits::default()
        ),
        [
            "item.xml: 6:5: xi:include names passage.xml#p2, whose fragment identifier XInclude does not allow"
        ]
    );
}

#[test]
fn an_inclusion_resolves_through_the_xml_base_of_the_elements_that_hold_it() {
    let fragment = hottext_fragment();
    let body = r#"    <div xml:base="fragments/"><xi:include href="rtest01-fragment.xml"/></div>"#;
    let package = support::read(&[
        (
            "imsmanifest.xml",
            &manifest(&[], &["fragments/rtest01-fragment.xml"]),
        ),
        ("item.xml", &support::item("rtest01", "", body, "")),
        ("fragments/rtest01-fragment.xml", &fragment),
    ]);
    let expected = format!(r#"    <div xml:base="">{fragment}</div>"#);
    assert_eq!(package.item("item.xml"), Some(item(&expected)));
}

/// The files of a package whose item, `item.xml`, includes the fragment
/// `fragments/passage.xml`, whose root is a `div` holding `content`, and
/// declares the images `fragments/mars.png` and `images/moons.svg`.
fn package_with_fragment_elsewhere(content: &str) -> Vec<(&'static str, String)> {
    let image = r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.to_owned();
    vec![
        (
            "imsmanifest.xml",
            manifest(
                &["fragments/mars.png", "images/moons.svg"],
                &["fragments/passage.xml"],
            ),
        ),
        (
            "item.xml",
            support::item(
                "rtest01",
                "",
                r#"    <xi:include href="fragments/passage.xml"/>"#,
                "",
            ),
        ),
        (
            "fragments/passage.xml",
            format!("<div {QTI}>{content}</div>"),
        ),
        ("fragments/mars.png", image.clone()),
        ("images/moons.svg", image),
    ]
}

/// The files of `package`, each a path and its text, as borrowed text.
fn borrowed<'f>(package: &'f [(&'static str, String)]) -> Vec<(&'static str, &'f str)> {
    package
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect()
}

#[test]
fn a_file_a_fragment_of_another_directory_refers_to_resolves_against_the_fragment() {
    let content = r#"<p><img src="mars.png" alt="Mars"/><img src="../images/moons.svg#phobos" alt="Phobos"/></p>"#;
    let files = package_with_fragment_elsewhere(content);
    let package = support::read(&borrowed(&files));
    let read = &package.items()["item.xml"];
    let expected = format!(
        r#"<div {QTI}><p><img src="fragments/mars.png" alt="Mars"/><img src="images/moons.svg#phobos" alt="Phobos"/></p></div>"#
    );
    assert_eq!(package.item("item.xml"), Some(item(&expected)));
    let assets: Vec<&str> = read
        .assets
        .iter()
        .map(|asset| asset.path.as_str())
        .collect();
    assert_eq!(assets, ["fragments/mars.png", "images/moons.svg"]);
}

/// qti/content-packages#Reference to no directory of the package
#[test]
fn a_reference_whose_xml_base_names_no_directory_of_the_package_is_rejected() {
    let body =
        r#"    <div xml:base="https://example.org/"><p><img src="mars.png" alt="Mars"/></p></div>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&["mars.png"], &[])),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("mars.png", "PNG"),
            ],
            Limits::default()
        ),
        ["item.xml: mars.png does not resolve to a file of the package"]
    );
}

#[test]
fn an_xml_base_inside_a_fragment_resolves_against_the_fragment() {
    let content = r#"<div xml:base="../images/"><p><img src="moons.svg" alt="Moons"/></p><p xml:base="../fragments/"><img src="mars.png" alt="Mars"/></p></div>"#;
    let files = package_with_fragment_elsewhere(content);
    let package = support::read(&borrowed(&files));
    let expected = format!(
        r#"<div {QTI}><div xml:base=""><p><img src="images/moons.svg" alt="Moons"/></p><p xml:base=""><img src="fragments/mars.png" alt="Mars"/></p></div></div>"#
    );
    assert_eq!(package.item("item.xml"), Some(item(&expected)));
}

#[test]
fn each_image_candidate_of_a_fragment_of_another_directory_resolves_against_the_fragment() {
    let content = r#"<p><picture><source srcset="mars.png 1x, ../images/moons.svg 2x"/><img src="mars.png" alt="Mars"/></picture></p>"#;
    let files = package_with_fragment_elsewhere(content);
    let package = support::read(&borrowed(&files));
    let expected = format!(
        r#"<div {QTI}><p><picture><source srcset="fragments/mars.png 1x, images/moons.svg 2x"/><img src="fragments/mars.png" alt="Mars"/></picture></p></div>"#
    );
    assert_eq!(package.item("item.xml"), Some(item(&expected)));
}

#[test]
fn the_references_of_a_section_included_from_another_directory_resolve_against_it() {
    let resources = r#"<resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/><file href="moons/settings.json"/></resource>
<resource identifier="fragments" type="imsqti_fragment_xmlv3p0"><file href="moons/section.xml"/><file href="moons/pool.xml"/></resource>
<resource identifier="deimos" type="imsqti_section_xmlv3p0" href="moons/deimos.xml"><file href="moons/deimos.xml"/></resource>
<resource identifier="phobos" type="imsqti_item_xmlv3p0" href="moons/phobos.xml"><file href="moons/phobos.xml"/></resource>
<resource identifier="titan" type="imsqti_item_xmlv3p0" href="moons/titan.xml"><file href="moons/titan.xml"/></resource>"#;
    let test = format!(
        r#"<qti-assessment-test {QTI} xmlns:xi="http://www.w3.org/2001/XInclude" identifier="t" title="Test">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Moons" visible="true"><xi:include href="moons/section.xml"/></qti-assessment-section>
    <qti-assessment-section identifier="A" title="Titan" visible="true"><xi:include href="moons/pool.xml"/><qti-assessment-item-ref identifier="I2" href="moons/titan.xml"/></qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
    );
    // The item, section, and adaptive section references the included
    // content holds name files beside it, in `moons/`; an adaptive section
    // is a member of its test part, its selection included in place.
    let section = format!(
        r#"<qti-assessment-section {QTI} identifier="M" title="Moons" visible="true">
  <qti-assessment-item-ref identifier="I1" href="phobos.xml"/>
  <qti-assessment-section-ref identifier="D" href="deimos.xml"/>
</qti-assessment-section>"#
    );
    let pool = format!(
        r#"<qti-adaptive-selection {QTI}>
  <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/>
  <qti-adaptive-settings-ref identifier="settings" href="settings.json"/>
</qti-adaptive-selection>"#
    );
    let deimos = format!(
        r#"<qti-assessment-section {QTI} identifier="D" title="Deimos" visible="true"><qti-assessment-item-ref identifier="I3" href="phobos.xml"/></qti-assessment-section>"#
    );
    let package = support::read(&[
        ("imsmanifest.xml", &support::manifest(resources)),
        ("test.xml", &test),
        ("moons/section.xml", &section),
        ("moons/pool.xml", &pool),
        ("moons/deimos.xml", &deimos),
        ("moons/settings.json", "{}"),
        (
            "moons/phobos.xml",
            &support::item("phobos", "", "    <p>Phobos</p>", ""),
        ),
        (
            "moons/titan.xml",
            &support::item("titan", "", "    <p>Titan</p>", ""),
        ),
    ]);
    let read = &package.tests()[0];
    let items: Vec<(&str, &str)> = read
        .item_paths
        .iter()
        .map(|(identifier, path)| (identifier.as_str(), path.as_str()))
        .collect();
    assert_eq!(
        items,
        [("I1", "moons/phobos.xml"), ("I2", "moons/titan.xml")]
    );
    let sections: Vec<(&str, &str)> = read
        .section_paths
        .iter()
        .map(|(identifier, path)| (identifier.as_str(), path.as_str()))
        .collect();
    assert_eq!(sections, [("D", "moons/deimos.xml")]);
    let assets: Vec<&str> = read
        .assets
        .iter()
        .map(|asset| asset.path.as_str())
        .collect();
    assert_eq!(assets, ["moons/settings.json"]);
}

#[test]
fn a_file_reference_of_a_fragment_that_leaves_the_package_is_rejected_in_the_fragment() {
    let files = package_with_fragment_elsewhere(r#"<p><img src="../../mars.png" alt="Mars"/></p>"#);
    assert_eq!(
        rejections(&borrowed(&files), Limits::default()),
        ["fragments/passage.xml: ../../mars.png does not resolve to a file of the package"]
    );
}

#[test]
fn an_absolute_url_in_a_fragment_of_another_directory_is_rejected_as_written() {
    let files = package_with_fragment_elsewhere(
        r#"<p><img src="https://example.org/mars.png" alt="Mars"/></p>"#,
    );
    assert_eq!(
        rejections(&borrowed(&files), Limits::default()),
        [
            "item.xml: https://example.org/mars.png is an absolute URL, and every asset is a file of the package"
        ]
    );
}

/// Each fragment holds an inclusion of the next inside 40 nested fallbacks,
/// which add no element to the document.
///
/// qti/content-packages#Fallbacks nested through fragments
#[test]
fn fallbacks_that_nest_through_fragments_deeper_than_the_depth_limit_are_rejected() {
    let names: Vec<String> = (0..4).map(|index| format!("f{index}.xml")).collect();
    let fragments: Vec<String> = (1..5)
        .map(|next| {
            let open = r#"<xi:include href="absent.xml"><xi:fallback>"#.repeat(40);
            let close = "</xi:fallback></xi:include>".repeat(40);
            format!(
                r#"<div {QTI} xmlns:xi="http://www.w3.org/2001/XInclude">{open}<xi:include href="f{next}.xml"/>{close}</div>"#
            )
        })
        .collect();
    let declared: Vec<&str> = names.iter().map(String::as_str).collect();
    let manifest = manifest(&[], &declared);
    let item = support::item("rtest01", "", r#"    <xi:include href="f0.xml"/>"#, "");
    let mut files = vec![
        ("imsmanifest.xml", manifest.as_str()),
        ("item.xml", item.as_str()),
    ];
    files.extend(
        declared
            .iter()
            .copied()
            .zip(fragments.iter().map(String::as_str)),
    );
    assert_eq!(
        rejections(&files, Limits::default()),
        [
            "item.xml: 6:5: the inclusions nest the document's elements or one another deeper than 100"
        ]
    );
}

/// qti/content-packages#Inclusions that pass the reader's limit of elements
#[test]
fn inclusions_that_expand_a_document_beyond_the_limit_of_elements_are_rejected() {
    let half = format!("<div {QTI}>{}</div>", "<p/>".repeat(50_000));
    let body = r#"    <xi:include href="half.xml"/>
    <xi:include href="half.xml"/>
    <xi:include href="half.xml"/>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&[], &["half.xml"])),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("half.xml", &half),
            ],
            Limits::default()
        ),
        ["item.xml: 7:5: the inclusions expand the document beyond 100000 elements and attributes"]
    );
}

/// qti/content-packages#Inclusions that reach the reader's limit of elements
#[test]
fn inclusions_that_expand_a_document_to_the_limit_of_elements_and_no_further_are_read() {
    let files = |paragraphs: usize| {
        [
            ("imsmanifest.xml", manifest(&[], &["f.xml"])),
            (
                "item.xml",
                support::item("rtest01", "", r#"    <xi:include href="f.xml"/>"#, ""),
            ),
            (
                "f.xml",
                format!("<div {QTI}>{}</div>", "<p/>".repeat(paragraphs)),
            ),
        ]
    };
    // The item holds 17 elements and attributes besides the fragment, whose
    // `div` is 2 more.
    let at_the_limit = files(99_981);
    support::read(
        &at_the_limit
            .each_ref()
            .map(|(path, text)| (*path, text.as_str())),
    );
    let past_it = files(99_982);
    assert_eq!(
        rejections(
            &past_it
                .each_ref()
                .map(|(path, text)| (*path, text.as_str())),
            Limits::default()
        ),
        ["item.xml: 6:5: the inclusions expand the document beyond 100000 elements and attributes"]
    );
}

/// qti/content-packages#Text that XML does not allow
#[test]
fn a_text_that_holds_no_xml_character_is_rejected() {
    let body = r#"    <p><xi:include href="name.txt" parse="text"/></p>"#;
    assert_eq!(
        rejections(
            &[
                ("imsmanifest.xml", &manifest(&["name.txt"], &[])),
                ("item.xml", &support::item("rtest01", "", body, "")),
                ("name.txt", "Ada\0Lovelace"),
            ],
            Limits::default()
        ),
        [
            "item.xml: 6:8: xi:include includes name.txt as text, which holds U+0000, no XML character"
        ]
    );
}

/// A reference in a fallback is resolved only where the fallback is taken.
#[test]
fn a_fallback_not_taken_refers_to_nothing() {
    let passage = |included: &str| {
        format!(
            r#"<div {QTI} xmlns:xi="http://www.w3.org/2001/XInclude"><xi:include href="{included}"><xi:fallback><p><img src="../../mars.svg" alt="Mars"/></p></xi:fallback></xi:include></div>"#
        )
    };
    let body = r#"    <xi:include href="fragments/passage.xml"/>"#;
    let read = |included: &str| {
        support::text_archive(&[
            (
                "imsmanifest.xml",
                &manifest(&[], &["fragments/passage.xml", "fragments/mars.xml"]),
            ),
            ("item.xml", &support::item("rtest01", "", body, "")),
            ("fragments/passage.xml", &passage(included)),
            ("fragments/mars.xml", &format!("<p {QTI}>Mars</p>")),
        ])
    };
    let package = Package::read(&read("mars.xml"), Limits::default()).expect("it reads");
    let text = package
        .item("item.xml")
        .expect("the package holds the item")
        .to_xml();
    assert!(text.contains("<p>Mars</p>"), "{text}");
    assert_eq!(
        support::rejections(&read("venus.xml"), Limits::default()),
        ["fragments/passage.xml: ../../mars.svg does not resolve to a file of the package"]
    );
}

#[test]
fn inclusions_nest_a_document_to_the_limit_and_no_deeper() {
    let nested = |depth: usize, inner: &str| {
        format!("{}{inner}{}", "<div>".repeat(depth), "</div>".repeat(depth))
    };
    let outer = format!(
        r#"<div {QTI} xmlns:xi="http://www.w3.org/2001/XInclude">{}</div>"#,
        nested(50, r#"<xi:include href="inner.xml"/>"#)
    );
    let manifest = manifest(&[], &["outer.xml", "inner.xml"]);
    let item = support::item("rtest01", "", r#"    <xi:include href="outer.xml"/>"#, "");
    // The item, its body, and the roots of both fragments are 4 elements of
    // the 100.
    for (depth, expected) in [
        (46, None),
        (
            47,
            Some(
                "item.xml: 6:5: the inclusions nest the document's elements or one another deeper than 100",
            ),
        ),
    ] {
        let inner = format!("<div {QTI}>{}</div>", nested(depth, ""));
        let files = [
            ("imsmanifest.xml", manifest.as_str()),
            ("item.xml", &item),
            ("outer.xml", &outer),
            ("inner.xml", &inner),
        ];
        let read = Package::read(&support::text_archive(&files), Limits::default());
        let rejection = read.err().map(|error| error.to_string());
        assert_eq!(rejection.as_deref(), expected, "{depth}");
    }
}

#[test]
fn inclusions_beside_one_another_do_not_nest() {
    let body = r#"    <xi:include href="passage.xml"/>
    <xi:include href="missing.xml"><xi:fallback><p>No passage</p></xi:fallback></xi:include>
"#;
    support::read(&[
        ("imsmanifest.xml", &manifest(&[], &["passage.xml"])),
        (
            "item.xml",
            &support::item("rtest01", "", &body.repeat(101), ""),
        ),
        ("passage.xml", &format!("<p {QTI}>Mars</p>")),
    ]);
}

/// The package path `name` denotes.
fn path(name: &str) -> PackagePath {
    package_path(name).expect("the name is a package path")
}

#[test]
fn the_files_a_document_includes_are_found_before_they_are_read_and_then_included() {
    let body = r#"    <xi:include href="../fragments/moons.xml"/>
    <p><a href="../fragments/linked.xml">Moons</a></p>
    <xi:include href="../fragments/absent.xml"><xi:fallback><p>No passage</p></xi:fallback></xi:include>"#;
    let item = support::item("mars", "", body, "");
    let moons = format!(
        r#"<div {QTI} xmlns:xi="http://www.w3.org/2001/XInclude"><p><img src="moons.svg" alt="Moons"/> <xi:include href="names.txt" parse="text"/></p></div>"#
    );
    let mut tree = xml::parse(&item).expect("the item parses");
    let item_path = path("items/mars.xml");
    assert_eq!(
        included_files(&tree, &item_path),
        [
            (path("fragments/absent.xml"), IncludeParse::Xml),
            (path("fragments/moons.xml"), IncludeParse::Xml),
        ]
        .into(),
        "an inclusion inside a fallback is found"
    );
    let fragment = xml::parse(&moons).expect("the fragment parses");
    assert_eq!(
        included_files(&fragment, &path("fragments/moons.xml")),
        [(path("fragments/names.txt"), IncludeParse::Text)].into()
    );

    let files = BTreeMap::from([
        (path("fragments/moons.xml"), Bytes::from(moons).into()),
        (
            path("fragments/names.txt"),
            Bytes::from("Phobos and Deimos").into(),
        ),
    ]);
    resolve_inclusions(&mut tree, &item_path, &files, Limits::default())
        .expect("every inclusion resolves");
    let resolved = AssessmentItem::read_tree(&tree).expect("the resolved item reads");
    let body = resolved.to_xml();
    assert!(
        body.contains(r#"<img src="../fragments/moons.svg" alt="Moons"/> Phobos and Deimos"#),
        "{body}"
    );
    assert!(body.contains("<p>No passage</p>"), "{body}");
}

#[test]
fn an_inclusion_of_a_file_not_given_is_rejected_where_it_is() {
    let item = support::item("mars", "", r#"    <xi:include href="moons.xml"/>"#, "");
    let mut tree = xml::parse(&item).expect("the item parses");
    let error = resolve_inclusions(
        &mut tree,
        &path("items/mars.xml"),
        &BTreeMap::new(),
        Limits::default(),
    )
    .expect_err("moons.xml is not given");
    let rejections: Vec<String> = error.rejections().iter().map(ToString::to_string).collect();
    assert_eq!(
        rejections,
        [
            "items/mars.xml: 6:5: xi:include names moons.xml, which no fragment resource or the including resource declares, and holds no xi:fallback"
        ]
    );
}

/// The test of interpretation INT-055 of the conformance suite.
#[test]
fn the_schema_location_of_an_included_document_is_dropped() {
    let test = format!(
        r#"<qti-assessment-test {QTI} xmlns:xi="http://www.w3.org/2001/XInclude" identifier="moons" title="Moons">
             <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section identifier="S" title="Moons" visible="true">
                 <xi:include href="phobos.xml"/>
               </qti-assessment-section>
             </qti-test-part>
           </qti-assessment-test>"#
    );
    let phobos = format!(
        r#"<qti-assessment-section {QTI} xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
               xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd"
               identifier="S2" title="Phobos" visible="true">
             <qti-assessment-item-ref identifier="I1" href="phobos-item.xml"/>
           </qti-assessment-section>"#
    );
    let mut tree = xml::parse(&test).expect("the test parses");
    let files = BTreeMap::from([(path("phobos.xml"), Bytes::from(phobos).into())]);
    resolve_inclusions(&mut tree, &path("test.xml"), &files, Limits::default())
        .expect("every inclusion resolves");
    let resolved = AssessmentTest::read_tree_with_sections(&tree, |_, _| None)
        .expect("the included section reads without the schema location");
    let references: Vec<&str> = resolved
        .item_refs()
        .map(|item_ref| item_ref.identifier.as_str())
        .collect();
    assert_eq!(references, ["I1"]);
}
