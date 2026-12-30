//! The memory that reading and writing a package take, counted by the
//! allocator of this process, so that each test holds [`COUNTING`] while it
//! runs.

use std::fmt::Write;
use std::sync::Mutex;

use bytes::Bytes;
use peak_alloc::PeakAlloc;
use provatia_qti_package::{Limits, MAX_STYLESHEET_BYTES, Package, PackageBuilder, PackageError};

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc;

/// What an instance of the kernel gives a package of few bytes.
const LIMIT: u64 = 256 * 1024 * 1024;

/// The namespace declaration of QTI 3 content, for the root of a document.
const QTI: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0""#;

/// Held by the test that counts, so that no other allocates meanwhile.
static COUNTING: Mutex<()> = Mutex::new(());

/// qti/content-packages#Documents beyond the memory
/// qti/content-packages#Items with long names
/// qti/content-packages#Elements with attributes, and a long value
/// qti/content-packages#References at a long path
/// qti/content-packages#Patterns of many parts
#[test]
fn the_documents_of_a_package_take_no_more_memory_than_the_limit() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Ten items of 900,000 paragraphs each, in an archive of 178 kB.
    let paragraphs = item(&"<p/>".repeat(900_000));
    let hostile = package(&vec![paragraphs; 10], "");
    assert!(hostile.len() < 200_000, "{} bytes", hostile.len());
    let (package, peak) = read_within(&hostile, LIMIT);
    let error = package.expect_err("the documents take more than the limit");
    assert_eq!(
        error.to_string(),
        "items/0.xml: reading the documents takes more than the limit of 268435456 bytes of \
         memory for a package; split the package into smaller ones"
    );
    assert!((1..LIMIT).contains(&peak), "reading took {peak} bytes");

    // The count is at least what reading takes: each package is refused
    // within a limit of the memory it took. It is no more than the percentage
    // given, since a count too high refuses a package that has room.
    let references = references();
    for (name, percent, archive) in markup()
        .iter()
        .chain(&references)
        .chain(&variables_and_modules())
    {
        let (package, peak) = read(archive, Limits::default());
        package.unwrap_or_else(|error| panic!("{name}: {error}"));
        let (package, _) = read_within(archive, peak);
        assert!(package.is_err(), "{name}: more than counted, {peak}");
        let (package, _) = read_within(archive, peak * percent / 100);
        assert!(
            package.is_ok(),
            "{name}: counted at more than {percent}% of {peak}"
        );
    }

    // Each reference counts before the next is resolved, so that a package
    // refused within half of what it takes has taken no more than that half.
    for (name, _, archive) in &references {
        let (_, peak) = read(archive, Limits::default());
        let (_, taken) = read_within(archive, peak / 2);
        assert!(taken <= peak / 2, "{name}: {taken} taken of half {peak}");
    }
}

/// qti/content-packages#Document longer than the memory
#[test]
fn a_document_that_cannot_fit_is_rejected_before_it_is_expanded() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let limit = 20_000_000;
    let blank = " ".repeat(25_000_000);
    let includes = item(
        r#"<p><xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="../a.txt" parse="text"/></p>"#,
    );
    let beside = |items: String, path: &str| {
        let file = (path.to_owned(), blank.clone().into_bytes());
        with_files(&[items], "", "", vec![file])
    };
    let resolution = "modules/module_resolution.js";
    for (file, archive) in [
        ("items/0.xml", package(&[item(&blank)], "")),
        ("items/0.xml", beside(includes, "a.txt")),
        (resolution, beside(graph_item("graph", ""), resolution)),
        (
            "imsmanifest.xml",
            with_files(&[item("<p/>")], "", &lom(&blank), Vec::new()),
        ),
    ] {
        let (package, peak) = read_within(&archive, limit);
        let error = package.expect_err("the document takes more than the limit");
        let refusal = format!(
            "{file}: reading the documents takes more than the limit of 20000000 bytes of memory \
             for a package; split the package into smaller ones"
        );
        let first = error.rejections().first();
        assert_eq!(first.map(ToString::to_string), Some(refusal));
        assert!((1..limit).contains(&peak), "{file} took {peak} bytes");
    }
}

/// qti/content-packages#Stylesheet one byte too long
#[test]
fn a_stylesheet_past_its_limit_is_rejected_before_it_is_expanded() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let limit = usize::try_from(MAX_STYLESHEET_BYTES).expect("the limit fits");
    // The byte that takes the most to read, and names nothing.
    for (length, is_read) in [(limit, true), (limit + 1, false), (90_000_000, false)] {
        let css = ("a.css".to_owned(), vec![0xff; length]);
        let archive = with_files(&[item("<p/>")], "", "", vec![css]);
        let (package, peak) = read(&archive, Limits::default());
        assert_eq!(
            package.err().map(|error| error.to_string()),
            (!is_read).then(|| {
                "a.css: the stylesheet is larger than 2097152 bytes; put the fonts and the \
                 pictures it holds into files of their own"
                    .to_owned()
            })
        );
        assert!((1..30_000_000).contains(&peak), "{length} took {peak}");
    }
}

/// qti/content-packages#Image that compressing made no smaller
#[test]
fn reading_a_package_holds_no_copy_of_its_files() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The high bytes of a linear congruential generator, which DEFLATE
    // cannot make smaller.
    let next = |state: &u64| {
        Some(
            state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1),
        )
    };
    let image: Vec<u8> = std::iter::successors(Some(1), next)
        .map(|state| state.to_be_bytes()[0])
        .take(1_000_000)
        .collect();
    let archive = with_files(
        &[item(r#"<p><img src="mars.png" alt=""/></p>"#)],
        "",
        "",
        vec![("items/mars.png".to_owned(), image)],
    );
    assert!(archive.len() > 1_000_000, "{} bytes", archive.len());
    let (package, peak) = read(&archive, Limits::default());
    package.expect("the package reads");
    assert!((1..100_000).contains(&peak), "reading took {peak} bytes");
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
    let written = package.write();
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    assert!(written.len() < 100_000, "{} bytes", written.len());
    assert!((1..image / 10).contains(&peak), "writing took {peak} bytes");
}

/// qti/content-packages#Manifest and documents that do not fit together
#[test]
fn building_a_package_takes_no_more_memory_than_the_limit() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let sections = vec![section_of(&tables()); 4];
    // The documents are counted at 24.5 MB, and the manifest at 24. A text
    // takes the most for what is counted of it once it is read.
    let metadata = lom(&format!("<a>{}</a>", "a".repeat(1_000_000)));
    let limit = 25_000_000;
    build(&package(&sections, ""), limit)
        .0
        .expect("the documents fit");
    let described = with_files(&vec![item("<p/>"); 4], "", &metadata, Vec::new());
    build(&described, limit).0.expect("the manifest fits");

    let (built, peak) = build(&with_files(&sections, "", &metadata, Vec::new()), limit);
    built.expect_err("the two do not fit together");
    assert!((1..limit).contains(&peak), "building took {peak} bytes");
}

/// A package in which one estimate decides: its name, the most that its memory
/// may be counted at, in percent of what reading takes, and its archive.
type Construct = (&'static str, u64, Bytes);

/// Those of the elements, the attributes, and the text of a document.
fn markup() -> Vec<Construct> {
    let tables = tables();
    let roles =
        r#"a<table role="grid"><tr role="row"><td role="gridcell"/></tr></table>"#.repeat(2_000);
    let attributes = repeated(65, |place| format!(r#" data-a{place}="""#));
    let list = |item: &str, count| format!("<ol>{}</ol>", item.repeat(count));
    let long = format!(
        r#"<qti-outcome-declaration identifier="O" cardinality="single" base-type="string"><qti-default-value><qti-value>{}</qti-value></qti-default-value></qti-outcome-declaration>"#,
        "a".repeat(200_000)
    );
    let identifiers = "a ".repeat(20_000);
    let one = |body: &str| package(&[item(body)], "");
    vec![
        ("tables", 250, one(&format!("<div>{tables}</div>"))),
        (
            "tables with an ID",
            190,
            one(&repeated(1_025, |place| {
                format!(r#"<table id="t{place}"/>"#)
            })),
        ),
        // The package keeps the model of a section, and none of an item.
        (
            "tables of sections",
            260,
            package(&vec![section_of(&tables); 4], ""),
        ),
        (
            "empty tables of sections",
            250,
            package(&vec![section_of(&"<table/>".repeat(2_000)); 4], ""),
        ),
        (
            "tables with roles",
            150,
            package(&vec![section_of(&roles); 4], ""),
        ),
        (
            "elements with an attribute",
            220,
            one(&list(r#"<li data-a=""/>"#, 1_500)),
        ),
        (
            "elements with many attributes",
            180,
            one(&list(&format!("<li{attributes}/>"), 90)),
        ),
        (
            "a long value",
            160,
            package(&[declaring(&long, "<p/>")], ""),
        ),
        (
            "identifiers",
            200,
            one(&format!(r#"<p id="a" aria-labelledby="{identifiers}"/>"#)),
        ),
        (
            "metadata",
            230,
            with_files(
                &[item("<p/>")],
                "",
                &lom(&r#"<a b=""/>"#.repeat(5_000)),
                Vec::new(),
            ),
        ),
        ("resources", 130, of_one_file(1_025)),
        (
            "small items",
            240,
            package(&vec![item("<p>Mars</p>"); 500], ""),
        ),
    ]
}

/// Those of the references of a document.
fn references() -> Vec<Construct> {
    let name = "n".repeat(1_000);
    let references = repeated(2_000, |place| {
        format!(r#"<qti-assessment-item-ref identifier="r{place}" href="items/0.xml"/>"#)
    });
    let images = |href: &str| format!(r#"<p><img src="{href}" alt=""/></p>"#).repeat(100);
    // Each file that these name in a few characters is at a path of 1,006.
    let candidates = format!(
        r#"<p><picture><source srcset="{}"/><img src="0.xml" alt=""/></picture></p>"#,
        "0.xml 1x, ".repeat(999)
    );
    let many = |kind: &str| {
        repeated(1_000, |place| {
            format!(r#"<qti-assessment-{kind}-ref identifier="r{place}" href="0.xml"/>"#)
        })
    };
    let beside = |documents: &[String]| in_directory(&name, documents, "", "", Vec::new());
    vec![
        ("references", 150, package(&[item("<p/>")], &references)),
        (
            "images",
            630,
            package(&vec![item(&images("0.xml")); 50], ""),
        ),
        (
            "images at a long path",
            170,
            beside(&vec![item(&candidates); 5]),
        ),
        (
            "stimuli at a long path",
            350,
            beside(&[stimulus("<p/>"), declaring(&many("stimulus"), "<p/>")]),
        ),
        (
            "items at a long path",
            180,
            beside(&[item("<p/>"), section(&many("item"))]),
        ),
        (
            "sections at a long path",
            270,
            beside(&[section(""), section(&many("section"))]),
        ),
        (
            "long references of stimuli",
            200,
            package(&vec![stimulus(&images(&format!("0.xml#{name}"))); 10], ""),
        ),
    ]
}

/// Those of the variables and the modules of an item.
fn variables_and_modules() -> Vec<Construct> {
    let name = "n".repeat(1_000);
    let variables = repeated(250, |place| {
        format!(r#"<qti-outcome-declaration identifier="{name}{place}" cardinality="single"/>"#)
    });
    let modules = repeated(250, |place| {
        format!(r#"<qti-interaction-module id="{name}{place}" primary-path="graph.js"/>"#)
    });
    let modules = format!("<qti-interaction-modules>{modules}</qti-interaction-modules>");
    let locations = repeated(5_000, |place| format!(r#""{place}":"graph","#));
    let locations = format!(r#"{{"paths":{{{locations}"graph":"graph"}}}}"#);
    let graph = || ("graph.js".to_owned(), b"define([])".to_vec());
    // Each of as many pieces, classes, characters of one class, or branches
    // as a pattern may have.
    let patterns = [
        r"\W".repeat(5_000),
        format!("[{}]", r"\W".repeat(4_999)),
        format!("[{}]", "a".repeat(9_998)),
        "|".repeat(10_000),
    ];
    let matched = repeated(patterns.len(), |place| {
        format!(
            r#"<qti-response-declaration identifier="R{place}" cardinality="single" base-type="string"/>"#
        )
    });
    let matching = repeated(patterns.len(), |place| {
        let pattern = &patterns[place];
        format!(
            r#"<p><qti-text-entry-interaction response-identifier="R{place}" pattern-mask="{pattern}"/></p>"#
        )
    });
    vec![
        (
            "names of variables",
            190,
            package(&vec![declaring(&variables, "<p/>"); 8], ""),
        ),
        (
            "patterns",
            310,
            package(&[declaring(&matched, &matching)], ""),
        ),
        (
            "names of modules",
            210,
            with_files(
                &vec![graph_item(&format!("{name}0"), &modules); 8],
                "",
                "",
                vec![graph()],
            ),
        ),
        (
            "locations of modules",
            320,
            with_files(
                &[graph_item("graph", "")],
                "",
                "",
                vec![
                    graph(),
                    (
                        "modules/module_resolution.js".to_owned(),
                        locations.into_bytes(),
                    ),
                ],
            ),
        ),
    ]
}

/// What `written` gives for each place below `count`, one after another.
fn repeated(count: usize, written: impl Fn(usize) -> String) -> String {
    (0..count).map(written).collect()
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

/// As [`read`], within `document_memory_bytes`.
fn read_within(
    archive: &Bytes,
    document_memory_bytes: u64,
) -> (Result<Package, PackageError>, u64) {
    let limits = Limits {
        document_memory_bytes,
        ..Limits::default()
    };
    read(archive, limits)
}

/// The archive built within `document_memory_bytes` of what the package of
/// `archive` holds, and the most bytes that building it held.
fn build(archive: &Bytes, document_memory_bytes: u64) -> (Result<Bytes, PackageError>, u64) {
    let package = Package::read(archive, Limits::default()).expect("the package reads");
    let mut builder = PackageBuilder::new("package".parse().expect("it is an identifier"));
    for resource in &package.manifest().resources {
        let files = resource.files.iter().map(|file| {
            let packaged = package.file(file.path.as_str());
            let bytes = packaged.expect("the package holds the file").bytes();
            (file.path.clone(), bytes)
        });
        builder.resource(resource.clone(), files.collect::<Vec<_>>());
    }
    drop(package);
    let before = ALLOCATOR.current_usage();
    ALLOCATOR.reset_peak_usage();
    let built = builder.build(Limits {
        document_memory_bytes,
        ..Limits::default()
    });
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    (built, u64::try_from(peak).expect("a peak fits in 64 bits"))
}

/// The content that takes the most memory for its length.
fn tables() -> String {
    "a<table><tr><td/></tr></table>".repeat(2_000)
}

/// A section whose rubric block holds `tables`.
fn section_of(tables: &str) -> String {
    section(&format!(
        r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body>{tables}</qti-content-body></qti-rubric-block>"#
    ))
}

/// A section of `parts`.
fn section(parts: &str) -> String {
    format!(
        r#"<qti-assessment-section {QTI} identifier="s" title="t" visible="true">{parts}</qti-assessment-section>"#
    )
}

/// A stimulus with `body`.
fn stimulus(body: &str) -> String {
    format!(
        r#"<qti-assessment-stimulus {QTI} identifier="s" title="t"><qti-stimulus-body>{body}</qti-stimulus-body></qti-assessment-stimulus>"#
    )
}

/// The metadata of a resource, a LOM record of `content`.
fn lom(content: &str) -> String {
    format!(r#"<metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM">{content}</lom></metadata>"#)
}

/// An item with `body`.
fn item(body: &str) -> String {
    declaring("", body)
}

/// An item with `declarations` of variables, and `body`.
fn declaring(declarations: &str, body: &str) -> String {
    format!(
        r#"<qti-assessment-item {QTI} identifier="i" title="t" time-dependent="false">{declarations}<qti-item-body>{body}</qti-item-body></qti-assessment-item>"#
    )
}

/// An item with an interaction of the module `name`, which declares `modules`.
fn graph_item(name: &str, modules: &str) -> String {
    declaring(
        r#"<qti-response-declaration identifier="R" cardinality="single" base-type="string"/>"#,
        &format!(
            r#"<qti-portable-custom-interaction response-identifier="R" module="{name}" custom-interaction-type-identifier="urn:graph">{modules}<qti-interaction-markup/></qti-portable-custom-interaction>"#
        ),
    )
}

/// The archive of `items`, each an item, a stimulus, or a section, and of a
/// test of `references` when it has any.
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
    files: Vec<(String, Vec<u8>)>,
) -> Bytes {
    in_directory("items", items, references, metadata, files)
}

/// The archive of [`with_files`], whose items stand in `directory`.
fn in_directory(
    directory: &str,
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
        let path = format!("{directory}/{place}.xml");
        let kind = ["stimulus", "section"]
            .into_iter()
            .find(|kind| item.starts_with(&format!("<qti-assessment-{kind}")))
            .unwrap_or("item");
        let written = write!(
            resources,
            r#"<resource identifier="i{place}" type="imsqti_{kind}_xmlv3p0" href="{path}">{metadata}<file href="{path}"/>{declared}</resource>"#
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
    files.push(("imsmanifest.xml".to_owned(), manifest(&resources)));
    Bytes::from(provatia_service_testing::content::archive(&files))
}

/// The archive of `count` resources that declare one file.
fn of_one_file(count: usize) -> Bytes {
    let resources = repeated(count, |place| {
        format!(
            r#"<resource identifier="r{place}" type="webcontent"><file href="a.png"/></resource>"#
        )
    });
    Bytes::from(provatia_service_testing::content::archive(&[
        ("a.png".to_owned(), Vec::new()),
        ("imsmanifest.xml".to_owned(), manifest(&resources)),
    ]))
}

/// The manifest of `resources`.
fn manifest(resources: &str) -> Vec<u8> {
    format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="package"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources>{resources}</resources></manifest>"#
    )
    .into_bytes()
}
