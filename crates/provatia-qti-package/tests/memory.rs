//! The memory that reading and writing a package take, counted by the
//! allocator of this process, so that each test holds [`COUNTING`] while it
//! runs.

use std::fmt::Write;
use std::sync::Mutex;

use bytes::Bytes;
use peak_alloc::PeakAlloc;
use provatia_qti_package::{Limits, Package, PackageError};

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc;

/// What an instance of the kernel gives a package of few bytes.
const LIMIT: u64 = 256 * 1024 * 1024;

/// The namespace declaration of QTI 3 content, for the root of a document.
const QTI: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0""#;

/// Held by the test that counts, so that no other allocates meanwhile.
static COUNTING: Mutex<()> = Mutex::new(());

/// qti/content-packages#Documents beyond the memory
#[test]
fn the_documents_of_a_package_take_no_more_memory_than_the_limit() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Ten items of 900,000 paragraphs each, in an archive of 178 kB.
    let paragraphs = item(&"<p/>".repeat(900_000));
    let hostile = package(&vec![paragraphs; 10], "");
    assert!(hostile.len() < 200_000, "{} bytes", hostile.len());
    let limits = Limits {
        document_memory_bytes: LIMIT,
        ..Limits::default()
    };
    let (read, peak) = read(&hostile, limits);
    let error = read.expect_err("the documents take more than the limit");
    assert_eq!(
        error.to_string(),
        "items/0.xml: reading the documents takes more than the limit of 268435456 bytes of \
         memory for a package; split the package into smaller ones"
    );
    assert!((1..LIMIT).contains(&peak), "reading took {peak} bytes");

    // The count is at least what reading takes: each package is refused
    // within a limit of the memory it took.
    for (name, archive) in &constructs() {
        let (package, peak) = self::read(archive, Limits::default());
        package.unwrap_or_else(|error| panic!("{name}: {error}"));
        let limits = Limits {
            document_memory_bytes: peak,
            ..Limits::default()
        };
        let (within, _) = self::read(archive, limits);
        assert!(within.is_err(), "{name}: reading took {peak} bytes");
    }
}

#[test]
fn writing_a_package_holds_no_file_whole() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let image = 50_000_000;
    let archive = with_files(
        &[item(r#"<p><img src="mars.png" alt=""/></p>"#)],
        "",
        "",
        vec![("items/mars.png".to_owned(), vec![0; image])],
    );
    let package = Package::read(&archive, Limits::default()).expect("the package reads");
    let before = ALLOCATOR.current_usage();
    ALLOCATOR.reset_peak_usage();
    let written = package.write().expect("the package is written");
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    assert!(written.len() < 100_000, "{} bytes", written.len());
    assert!((1..image / 10).contains(&peak), "writing took {peak} bytes");
}

/// Packages that each repeat one construct, with its name.
fn constructs() -> Vec<(&'static str, Bytes)> {
    let identifiers = "a ".repeat(20_000);
    let mut entries = String::new();
    for entry in 0..4_000 {
        let written = write!(
            entries,
            r#"<qti-map-entry map-key="{entry}" mapped-value="1"/>"#
        );
        written.expect("a string takes every write");
    }
    let mut references = String::new();
    for place in 0..10_000 {
        let written = write!(
            references,
            r#"<qti-assessment-item-ref identifier="r{place}" href="items/0.xml"/>"#
        );
        written.expect("a string takes every write");
    }
    let metadata = format!(
        r#"<metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM">{}</lom></metadata>"#,
        r#"<a b=""/>"#.repeat(20_000)
    );
    vec![
        ("paragraphs", package(&[item(&"<p/>".repeat(20_000))], "")),
        (
            "cells",
            package(
                &[item(&format!(
                    "<table><tr>{}</tr></table>",
                    "<td/>".repeat(20_000)
                ))],
                "",
            ),
        ),
        (
            "tables",
            package(
                &[item(&format!(
                    "<div>{}</div>",
                    "a<table><tr><td/></tr></table>".repeat(10_000)
                ))],
                "",
            ),
        ),
        (
            "identifiers",
            package(
                &[item(&format!(
                    r#"<p id="a" aria-labelledby="{identifiers}"/>"#
                ))],
                "",
            ),
        ),
        (
            "text",
            package(&[item(&format!("<p>{}</p>", "a".repeat(8_000_000)))], ""),
        ),
        (
            "images",
            package(
                &vec![item(&r#"<p><img src="0.xml" alt=""/></p>"#.repeat(1_000)); 20],
                "",
            ),
        ),
        (
            "mapping",
            package(
                &[format!(
                    r#"<qti-assessment-item {QTI} identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="R" cardinality="multiple" base-type="integer"><qti-mapping>{entries}</qti-mapping></qti-response-declaration></qti-assessment-item>"#
                )],
                "",
            ),
        ),
        (
            "small items",
            package(&vec![item("<p>Mars</p>"); 2_000], ""),
        ),
        ("references", package(&[item("<p/>")], &references)),
        (
            "metadata",
            with_files(&[item("<p/>")], "", &metadata, Vec::new()),
        ),
    ]
}

/// The package read from `archive` within `limits`, and the most bytes that
/// reading it held.
fn read(archive: &Bytes, limits: Limits) -> (Result<Package, PackageError>, u64) {
    let before = ALLOCATOR.current_usage();
    ALLOCATOR.reset_peak_usage();
    let package = Package::read(archive, limits);
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    (
        package,
        u64::try_from(peak).expect("a peak fits in 64 bits"),
    )
}

/// An item with `body`.
fn item(body: &str) -> String {
    format!(
        r#"<qti-assessment-item {QTI} identifier="i" title="t" time-dependent="false"><qti-item-body>{body}</qti-item-body></qti-assessment-item>"#
    )
}

/// The archive of `items`, and of a test of `references` when it has any.
fn package(items: &[String], references: &str) -> Bytes {
    with_files(items, references, "", Vec::new())
}

/// The archive of [`package`], whose items the manifest describes with
/// `metadata` and whose items' resources also declare `files`, each a path
/// and its bytes.
fn with_files(
    items: &[String],
    references: &str,
    metadata: &str,
    mut files: Vec<(String, Vec<u8>)>,
) -> Bytes {
    let mut resources = String::new();
    let mut declared = String::new();
    for (path, _) in &files {
        let written = write!(declared, r#"<file href="{path}"/>"#);
        written.expect("a string takes every write");
    }
    for (place, item) in items.iter().enumerate() {
        let path = format!("items/{place}.xml");
        let written = write!(
            resources,
            r#"<resource identifier="i{place}" type="imsqti_item_xmlv3p0" href="{path}">{metadata}<file href="{path}"/>{declared}</resource>"#
        );
        written.expect("a string takes every write");
        files.push((path, item.clone().into_bytes()));
    }
    if !references.is_empty() {
        resources.push_str(
            r#"<resource identifier="t" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/></resource>"#,
        );
        let test = format!(
            r#"<qti-assessment-test {QTI} identifier="t" title="t"><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="s" visible="true">{references}</qti-assessment-section></qti-test-part></qti-assessment-test>"#
        );
        files.push(("test.xml".to_owned(), test.into_bytes()));
    }
    let manifest = format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="package"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources>{resources}</resources></manifest>"#
    );
    files.push(("imsmanifest.xml".to_owned(), manifest.into_bytes()));
    Bytes::from(provatia_service_testing::content::archive(&files))
}
