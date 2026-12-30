use std::fmt::Write;

use bytes::Bytes;
use provatia_qti::{AssessmentItem, Identifier, xml};
use provatia_qti_package::{Limits, MAX_REJECTIONS_REPORTED, Package};

use crate::support::{self, METADATA, QTI, adaptive_package, half_credit, hrefs_and_paths};

/// qti/content-packages#Package read without writing
#[test]
fn the_planets_package_reads_with_every_reference_resolved_and_writes_no_file() {
    let archive = support::archive(&provatia_service_testing::content::files());
    let before = support::files_on_disk();
    let package = Package::read(&archive, Limits::default()).expect("the planets package reads");
    assert_eq!(
        support::files_on_disk(),
        before,
        "no file is created or changed"
    );
    assert_eq!(package.manifest().identifier.as_str(), "planets-package");

    let [test] = package.tests() else {
        panic!("the package holds one test")
    };
    assert_eq!(
        (test.source.resource.as_str(), test.source.path.as_str()),
        ("test", "test.xml")
    );
    assert_eq!(test.test.identifier.as_str(), "planets");
    let resolved: Vec<(&str, &str)> = test
        .item_paths
        .iter()
        .map(|(reference, path)| (reference.as_str(), path.as_str()))
        .collect();
    assert_eq!(
        resolved,
        [
            ("I1", "items/item-1.xml"),
            ("I2", "items/item-2.xml"),
            ("I3", "items/item-3.xml")
        ]
    );

    assert_eq!(package.items().len(), 3);
    let first = &package.items()["items/item-1.xml"];
    assert_eq!(first.source.resource.as_str(), "item-1");
    assert_eq!(first.identifier, Identifier::from_static("red-planet"));
    let assets: Vec<(&str, &str)> = first
        .assets
        .iter()
        .map(|asset| (asset.href.as_str(), asset.path.as_str()))
        .collect();
    assert_eq!(
        assets,
        [
            ("../styles/planets.css", "styles/planets.css"),
            ("../images/mars.png", "images/mars.png")
        ]
    );
    assert!(
        package
            .file("images/starfield.png")
            .is_some_and(|file| file.bytes().starts_with(b"\x89PNG"))
    );
}

/// qti/content-packages#File no resource declares
/// The test of interpretation INT-078 of the conformance suite.
#[test]
fn a_file_no_resource_declares_is_left_out_of_the_package() {
    let mut files = provatia_service_testing::content::files();
    files.push(("__MACOSX/._item-1.xml".to_owned(), vec![0, 5, 22, 7]));
    let package = Package::read(&support::archive(&files), Limits::default())
        .expect("a package whose declared files are valid reads");
    assert!(package.file("__MACOSX/._item-1.xml").is_none());
    let written = package.write();
    let rewritten = Package::read(&written, Limits::default()).expect("the written package reads");
    assert!(rewritten.file("__MACOSX/._item-1.xml").is_none());

    let mut edited = provatia_service_testing::content::edited(
        "items/item-1.xml",
        "../images/mars.png",
        "../images/phobos.png",
    );
    edited.push(("images/phobos.png".to_owned(), b"\x89PNG".to_vec()));
    assert_eq!(
        support::rejections(&support::archive(&edited), Limits::default()),
        [
            "items/item-1.xml: ../images/phobos.png does not resolve to a file of the package: the archive holds it, and no resource of the manifest declares it"
        ],
        "a reference to a file no resource declares does not resolve"
    );
}

/// qti/content-packages#Missing file and invalid item
#[test]
fn every_problem_is_reported_with_its_file() {
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::edited(
        "items/item-2.xml",
        "time-dependent=\"false\"",
        "time-dependent=\"maybe\"",
    )
    .into_iter()
    .filter(|(name, _)| name != "images/mars.png")
    .collect();
    assert_eq!(
        support::rejections(&support::archive(&files), Limits::default()),
        [
            "imsmanifest.xml: resource image-mars declares images/mars.png, which the package does not hold",
            "items/item-1.xml: ../images/mars.png does not resolve to a file of the package",
            "items/item-2.xml: 4:73: attribute time-dependent of qti-assessment-item is \"maybe\"; expected true, false, 1, or 0",
        ]
    );
}

/// qti/content-packages#Resource href naming an undeclared file
#[test]
fn a_resource_whose_href_names_a_file_no_resource_declares_is_rejected() {
    let resources = r#"<resource identifier="mars" type="imsqti_item_xmlv3p0" href="items/mars.xml"><file href="items/phobos.xml"/></resource>"#;
    let item = support::item("mars", "", "    <p>Mars</p>", "");
    assert_eq!(
        support::rejections(
            &support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(resources)),
                ("items/mars.xml", &item),
                ("items/phobos.xml", &item),
            ]),
            Limits::default()
        ),
        [
            "imsmanifest.xml: resource mars names items/mars.xml in its href, which no resource declares as a file"
        ]
    );
}

/// qti/content-packages#Image that an item shows twice
#[test]
fn a_problem_met_twice_is_reported_once() {
    let moon = r#"<p><img src="moon.png" alt="Phobos"/><img src="moon.png" alt="Phobos"/></p>"#;
    let resource = r#"<resource identifier="moon" type="imsqti_item_xmlv3p0" href="moon.xml"><file href="moon.xml"/></resource>"#;
    let archive = support::text_archive(&[
        ("imsmanifest.xml", &support::manifest(resource)),
        ("moon.xml", &support::item("moon", "", moon, "")),
    ]);
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        ["moon.xml: moon.png does not resolve to a file of the package"]
    );
}

/// qti/content-packages#Item that includes a file
#[test]
fn a_document_that_includes_a_file_of_the_package_is_rejected_where_it_does() {
    let resources = r#"<resource identifier="passage" type="imsqti_fragment_xmlv3p0"><file href="passage.xml"/></resource>
<resource identifier="moon" type="imsqti_item_xmlv3p0" href="moon.xml"><file href="moon.xml"/></resource>"#;
    let body = r#"<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="passage.xml"/>"#;
    let archive = support::text_archive(&[
        ("imsmanifest.xml", &support::manifest(resources)),
        ("moon.xml", &support::item("moon", "", body, "")),
        ("passage.xml", "<p>Mars has two moons.</p>"),
    ]);
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        [
            "moon.xml: 6:1: xi:include includes a file, and a document holds all of its content itself: write what the file holds in the place of xi:include"
        ]
    );
}

/// qti/content-packages#More than a hundred problems
#[test]
fn a_package_with_more_problems_than_are_reported_counts_the_rest() {
    let items: Vec<String> = (0..150)
        .map(|index| format!("items/{index:03}.xml"))
        .collect();
    let mut resources = String::new();
    for (index, path) in items.iter().enumerate() {
        write!(
            resources,
            r#"<resource identifier="item-{index}" type="imsqti_item_xmlv3p0" href="{path}"><file href="{path}"/></resource>"#
        )
        .expect("writing to a string succeeds");
    }
    let mut files: Vec<(String, Vec<u8>)> = vec![(
        "imsmanifest.xml".to_owned(),
        format!(
            r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="invalid">{METADATA}<organizations/><resources>{resources}</resources></manifest>"#
        )
        .into_bytes(),
    )];
    files.extend(
        items
            .into_iter()
            .map(|path| (path, b"<qti-assessment-item/>".to_vec())),
    );
    let error = Package::read(&support::archive(&files), Limits::default())
        .expect_err("the invalid items are rejected");
    assert_eq!(MAX_REJECTIONS_REPORTED, 100);
    assert_eq!((error.rejections().len(), error.omitted()), (100, 50));
    let files: Vec<Option<&str>> = error
        .rejections()
        .iter()
        .map(|rejection| rejection.file.as_deref())
        .collect();
    let expected: Vec<String> = (0..100)
        .map(|index| format!("items/{index:03}.xml"))
        .collect();
    assert_eq!(
        files,
        expected
            .iter()
            .map(|path| Some(path.as_str()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        error.rejections()[99].to_string(),
        "items/099.xml: 1:1: the root element is qti-assessment-item in no namespace; expected qti-assessment-item in the namespace http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    );
    assert!(
        error.to_string().ends_with("\n50 more problems were found"),
        "{error}"
    );
}

/// The bytes of `files` together.
fn total_bytes(files: &[(String, String)]) -> u64 {
    let bytes = files.iter().map(|(_, text)| text.len()).sum::<usize>();
    u64::try_from(bytes).expect("the size fits")
}

/// qti/content-packages#Document that two resources name
#[test]
fn a_document_that_two_resources_name_is_rejected() {
    let documents = [
        (
            "imsqti_item_xmlv3p0",
            support::item("mars", "", "    <p>Mars</p>", ""),
        ),
        (
            "imsqti_section_xmlv3p0",
            format!(
                r#"<qti-assessment-section {QTI} identifier="S" title="Moons" visible="true"/>"#
            ),
        ),
        (
            "imsqti_test_xmlv3p0",
            format!(
                r#"<qti-assessment-test {QTI} identifier="T" title="Test"><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="Moons" visible="true"/></qti-test-part></qti-assessment-test>"#
            ),
        ),
        (
            "imsqti_stimulus_xmlv3p0",
            format!(
                r#"<qti-assessment-stimulus {QTI} identifier="moons" title="Moons"><qti-stimulus-body><p>Two moons.</p></qti-stimulus-body></qti-assessment-stimulus>"#
            ),
        ),
        (
            "resourcemetadata/xml",
            r#"<lom xmlns="http://ltsc.ieee.org/xsd/LOM"/>"#.to_owned(),
        ),
    ];
    for (kind, document) in documents {
        let resource = |identifier: &str| {
            format!(
                r#"<resource identifier="{identifier}" type="{kind}" href="mars.xml"><file href="mars.xml"/></resource>"#
            )
        };
        let read = |identifiers: &[&str]| {
            let resources: String = identifiers.iter().copied().map(resource).collect();
            support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(&resources)),
                ("mars.xml", &document),
            ])
        };
        Package::read(&read(&["a"]), Limits::default())
            .unwrap_or_else(|error| panic!("{kind}: {error}"));
        assert_eq!(
            support::rejections(&read(&["a", "b", "c"]), Limits::default()),
            [
                "mars.xml: resources a and b both name the file as their document",
                "mars.xml: resources a and c both name the file as their document",
            ],
            "{kind}"
        );
    }
}

/// qti/content-packages#Section document that several tests include
#[test]
fn a_section_document_counts_again_in_each_test_that_includes_it() {
    let resource = |kind: &str, name: &str| {
        format!(
            r#"<resource identifier="{name}" type="imsqti_{kind}_xmlv3p0" href="{name}.xml"><file href="{name}.xml"/></resource>"#
        )
    };
    let test = |name: &str, sections: &str| {
        format!(
            r#"<qti-assessment-test {QTI} identifier="{name}" title="Test"><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">{sections}</qti-test-part></qti-assessment-test>"#
        )
    };
    let reference = r#"<qti-assessment-section-ref identifier="S" href="moons.xml"/>"#;
    // A selection reads the section document to learn whether it is required.
    let selecting = format!(
        r#"<qti-assessment-section identifier="T" title="Planets" visible="true"><qti-selection select="1"/>{reference}</qti-assessment-section>"#
    );
    let section =
        format!(r#"<qti-assessment-section {QTI} identifier="S" title="Moons" visible="true"/>"#);
    let again = 2 * section.len();
    let resources = [
        resource("section", "moons"),
        resource("test", "first"),
        resource("test", "second"),
    ];
    let files = [
        ("imsmanifest.xml", support::manifest(&resources.concat())),
        ("moons.xml", section),
        ("first.xml", test("first", reference)),
        ("second.xml", test("second", &selecting)),
    ]
    .map(|(path, text)| (path.to_owned(), text));
    let archive = support::owned_text_archive(&files);
    let again = u64::try_from(again).expect("the size fits");
    let limits = |package_bytes| Limits {
        package_bytes,
        ..Limits::default()
    };
    let enough = total_bytes(&files) + again;
    Package::read(&archive, limits(enough)).expect("the package is within the limit");
    assert_eq!(
        support::rejections(&archive, limits(enough - 1)),
        [format!(
            "second.xml: the files expand beyond the limit of {} bytes for a package",
            enough - 1
        )]
    );
}

/// qti/content-packages#Bank of 5,000 items
#[test]
fn a_bank_of_5000_items_is_read_within_256_mib() {
    const ITEMS: usize = 5_000;
    let choices: String = ["Mars", "Venus", "Earth", "Ceres"]
        .map(|planet| {
            format!(
                r#"<qti-simple-choice identifier="{planet}"><p class="choice"><em>{planet}</em></p></qti-simple-choice>"#
            )
        })
        .concat();
    let body = format!(
        "{}<qti-choice-interaction response-identifier=\"RESPONSE\" max-choices=\"1\" shuffle=\"true\"><qti-prompt>Which planet is red?</qti-prompt>{choices}</qti-choice-interaction>",
        r#"<p class="passage">Mars has <strong>two</strong> moons.</p>"#.repeat(23)
    );
    let item = support::item("rtest01", "", &body, "");
    let tree = xml::parse(&item).expect("the item parses");
    assert_eq!(nodes(&tree), 110);
    let resource = |kind: &str, name: &str| {
        format!(
            r#"<resource identifier="{name}" type="imsqti_{kind}_xmlv3p0" href="{name}.xml"><file href="{name}.xml"/></resource>"#
        )
    };
    let mut resources = resource("test", "test");
    let mut references = String::new();
    let mut files = Vec::new();
    for place in 0..ITEMS {
        let name = format!("item-{place}");
        resources.push_str(&resource("item", &name));
        write!(
            references,
            r#"<qti-assessment-item-ref identifier="{name}" href="{name}.xml"/>"#
        )
        .expect("a string takes every write");
        files.push((format!("{name}.xml"), item.clone()));
    }
    let test = format!(
        r#"<qti-assessment-test {QTI} identifier="bank" title="Bank"><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="S" visible="true">{references}</qti-assessment-section></qti-test-part></qti-assessment-test>"#
    );
    files.push(("test.xml".to_owned(), test));
    files.push(("imsmanifest.xml".to_owned(), support::manifest(&resources)));
    let limits = Limits {
        document_memory_bytes: 256 * 1024 * 1024,
        ..Limits::default()
    };
    let package = Package::read(&support::owned_text_archive(&files), limits)
        .expect("the bank is within the limit");
    assert_eq!(package.items().len(), ITEMS);
}

/// The elements and attributes of `element` and those inside it, namespace
/// declarations included.
fn nodes(element: &xml::Element) -> usize {
    let own = 1 + element.attributes.len() + element.namespaces.len();
    own + element.elements().map(nodes).sum::<usize>()
}

#[test]
fn a_manifest_problem_is_located_in_the_manifest() {
    let files = provatia_service_testing::content::edited(
        "imsmanifest.xml",
        "type=\"imsqti_item_xmlv3p0\" href=\"items/item-3.xml\"",
        "href=\"items/item-3.xml\"",
    );
    assert_eq!(
        support::rejections(&support::archive(&files), Limits::default()),
        ["imsmanifest.xml: 27:5: resource lacks the required attribute type"]
    );
}

#[test]
fn an_item_reference_to_no_item_is_reported() {
    let files = provatia_service_testing::content::edited(
        "test.xml",
        "items/item-3.xml",
        "items/item-4.xml",
    );
    assert_eq!(
        support::rejections(&support::archive(&files), Limits::default()),
        ["test.xml: item reference I3 names items/item-4.xml, which is not an item of the package"]
    );
}

#[test]
fn references_to_no_stimulus_and_to_no_section_document_are_reported() {
    let resources = r#"<resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/></resource>
<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/></resource>
<resource identifier="passage" type="webcontent" href="passage.xml"><file href="passage.xml"/></resource>"#;
    let test = format!(
        r#"<qti-assessment-test {QTI} identifier="t" title="Test">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section-ref identifier="S" href="sections/moons.xml"/>
  </qti-test-part>
</qti-assessment-test>"#
    );
    let stimulus_ref =
        "  <qti-assessment-stimulus-ref identifier=\"passage\" href=\"passage.xml\"/>\n";
    let item = support::item("item", stimulus_ref, "    <p>Mars</p>", "");
    let passage = format!(
        r#"<qti-assessment-stimulus {QTI} identifier="passage" title="Passage"><qti-stimulus-body><p>Mars</p></qti-stimulus-body></qti-assessment-stimulus>"#
    );
    assert_eq!(
        support::rejections(
            &support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(resources)),
                ("test.xml", &test),
                ("item.xml", &item),
                ("passage.xml", &passage),
            ]),
            Limits::default()
        ),
        [
            "item.xml: stimulus reference passage names passage.xml, which is not a stimulus of the package: the archive holds it, and the manifest declares no resource of the type imsqti_stimulus_xmlv3p0 for it",
            "test.xml: section reference S names sections/moons.xml, which is not a section of the package",
        ]
    );
}

/// What reading a package reports whose test names an item by
/// `item_reference`, and whose item shows the picture `picture`, when its
/// archive holds `one.xml` and `images/map.png` and its manifest declares
/// the test and `resources`.
fn rejections_of(item_reference: &str, picture: &str, resources: &str) -> Vec<String> {
    let test = format!(
        r#"<qti-assessment-test {QTI} identifier="t" title="Test">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="r" href="{item_reference}"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
    );
    let body = format!(r#"<p><img src="{picture}" alt="Mars"/></p>"#);
    let manifest = support::manifest(&format!(
        r#"<resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/></resource>{resources}"#
    ));
    support::rejections(
        &support::text_archive(&[
            ("imsmanifest.xml", &manifest),
            ("test.xml", &test),
            ("one.xml", &support::item("one", "", &body, "")),
            ("images/map.png", "\u{89}PNG"),
        ]),
        Limits::default(),
    )
}

/// qti/content-packages#Item that the manifest does not declare
/// qti/content-packages#Picture named in another case
/// qti/content-packages#Item declared as a test
#[test]
fn a_reference_that_finds_nothing_says_what_the_archive_holds() {
    let declared = |resource_type: &str, files: &str| {
        format!(
            r#"<resource identifier="one" type="{resource_type}" href="one.xml"><file href="one.xml"/>{files}</resource>"#
        )
    };
    let picture = r#"<file href="images/map.png"/>"#;
    let item = declared("imsqti_item_xmlv3p0", picture);
    let undeclared = "test.xml: item reference r names one.xml, which is not an item of the package: the archive holds it, and the manifest declares no resource of the type imsqti_item_xmlv3p0 for it";
    let cases = [
        (
            "one.xml",
            "images/map.png",
            String::new(),
            &[undeclared][..],
        ),
        (
            "one.xml",
            "images/map.png",
            declared("webcontent", picture),
            &[undeclared],
        ),
        (
            "One.xml",
            "images/map.png",
            item.clone(),
            &[
                "test.xml: item reference r names One.xml, which is not an item of the package: the archive holds one.xml, which differs in case",
            ],
        ),
        (
            "one.xml",
            "images/map.png",
            declared("imsqti_item_xmlv3p0", ""),
            &[
                "one.xml: images/map.png does not resolve to a file of the package: the archive holds it, and no resource of the manifest declares it",
            ],
        ),
        (
            "one.xml",
            "Images/Map.PNG",
            item,
            &[
                "one.xml: Images/Map.PNG does not resolve to a file of the package: the archive holds images/map.png, which differs in case",
            ],
        ),
        (
            "one.xml",
            "images/map.png",
            declared("imsqti_item_xmlv3p0", r#"<file href="images/Map.png"/>"#),
            &[
                "imsmanifest.xml: resource one declares images/Map.png, which the package does not hold: the archive holds images/map.png, which differs in case",
                "one.xml: images/map.png does not resolve to a file of the package: the archive holds it, and no resource of the manifest declares it",
            ],
        ),
        (
            "one.xml",
            "images/map.png",
            declared("imsqti_test_xmlv3p0", picture),
            &[
                undeclared,
                "imsmanifest.xml: resource one declares the type imsqti_test_xmlv3p0, and its document one.xml is of the type imsqti_item_xmlv3p0",
            ],
        ),
    ];
    for (item_reference, picture, resources, expected) in cases {
        assert_eq!(
            rejections_of(item_reference, picture, &resources),
            expected,
            "{item_reference} {picture} {resources}"
        );
    }
}

/// qti/content-packages#Image at an absolute URL
#[test]
fn an_asset_at_an_absolute_url_is_rejected_with_its_url() {
    let resources = r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="items/item.xml"><file href="items/item.xml"/></resource>"#;
    let body = r#"    <p><img src="http://farm3.static.flickr.com/mars.jpg" alt="Mars"/><img src="//example.org/phobos.jpg" alt="Phobos"/></p>"#;
    assert_eq!(
        support::rejections(
            &support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(resources)),
                ("items/item.xml", &support::item("item", "", body, "")),
            ]),
            Limits::default()
        ),
        [
            "items/item.xml: http://farm3.static.flickr.com/mars.jpg is an absolute URL, and every asset is a file of the package",
            "items/item.xml: //example.org/phobos.jpg is an absolute URL, and every asset is a file of the package",
        ]
    );
}

/// The archive of a package of one item whose body holds `body`, whose other
/// content is `after_body`, and which declares a stylesheet of the text `css`.
fn styled_item(body: &str, after_body: &str, css: &str) -> Bytes {
    let resources = r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/><file href="item.css"/></resource>"#;
    let stylesheet = "  <qti-stylesheet href=\"item.css\" type=\"text/css\"/>\n";
    support::text_archive(&[
        ("imsmanifest.xml", &support::manifest(resources)),
        (
            "item.xml",
            &support::item("item", stylesheet, body, after_body),
        ),
        ("item.css", css),
    ])
}

/// qti/content-packages#Asset at another host, wherever content names it
#[test]
fn an_asset_at_another_host_is_rejected_wherever_content_names_it() {
    let bodies = [
        r#"<div><audio src="{url}"/></div>"#,
        r#"<div><audio><source src="{url}"/></audio></div>"#,
        r#"<div><video src="{url}"/></div>"#,
        r#"<div><video poster="{url}"/></div>"#,
        r#"<div><video><track src="{url}"/></video></div>"#,
        r#"<p><img src="{url}" alt="Mars"/></p>"#,
        r#"<p><picture><source srcset="{url} 2x"/><img src="item.css" alt="Mars"/></picture></p>"#,
        r#"<p><object data="{url}" type="image/png"/></p>"#,
        r#"<p><ssml:audio xmlns:ssml="http://www.w3.org/2001/10/synthesis" src="{url}"/></p>"#,
        r#"<p><ssml:speak xmlns:ssml="http://www.w3.org/2001/10/synthesis" version="1.1" xml:lang="en"><ssml:lexicon uri="{url}" xml:id="moons"/></ssml:speak></p>"#,
        r#"<p><m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:mi><m:mglyph src="{url}" alt="Mars"/></m:mi></m:math></p>"#,
        r#"<p><m:math xmlns:m="http://www.w3.org/1998/Math/MathML" altimg="{url}"/></p>"#,
        r#"<qti-custom-interaction response-identifier="RESPONSE"><img src="{url}" alt="Mars"/></qti-custom-interaction>"#,
        r#"<qti-custom-interaction response-identifier="RESPONSE"><IMG src="item.css" srcset="{url} 2x"/></qti-custom-interaction>"#,
        r##"<qti-custom-interaction response-identifier="RESPONSE"><svg xmlns="http://www.w3.org/2000/svg"><use href="#cap"/><image href="{url}"/></svg></qti-custom-interaction>"##,
        r#"<p><m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:semantics><m:mi>x</m:mi><m:annotation-xml encoding="application/xhtml+xml"><img xmlns="http://www.w3.org/1999/xhtml" src="{url}"/></m:annotation-xml></m:semantics></m:math></p>"#,
        r#"<qti-rubric-block use="instructions" view="candidate"><qti-stylesheet href="{url}" type="text/css"/><qti-content-body/></qti-rubric-block>"#,
    ];
    let catalogs = [
        r#"<qti-card support="spoken"><qti-file-href mime-type="audio/mpeg">{url}</qti-file-href></qti-card>"#,
        r#"<qti-card support="glossary-on-screen"><qti-html-content><img src="{url}" alt="Mars"/></qti-html-content></qti-card>"#,
    ];
    let catalogs = catalogs.map(|card| {
        format!("<qti-catalog-info><qti-catalog id=\"c\">{card}</qti-catalog></qti-catalog-info>")
    });
    // Each is a URL of another host to a browser, which takes a backslash for
    // a slash and leaves out a tab and a line feed.
    for url in [
        "https://other.example/mars",
        "//other.example/mars",
        "ftp://other.example/mars",
        r"\\other.example\mars",
        r"/\other.example/mars",
        "/&#9;/other.example/mars",
        "https&#10;://other.example/mars",
    ] {
        let read = url.replace("&#9;", "\t").replace("&#10;", "\n");
        let expected = [format!(
            "item.xml: {read} is an absolute URL, and every asset is a file of the package"
        )];
        // White space ends a URL of a `srcset`.
        let documents = bodies
            .iter()
            .filter(|body| !(url.contains("&#") && body.contains("srcset")))
            .map(|body| (body.replace("{url}", url), String::new()))
            .chain(
                catalogs
                    .iter()
                    .map(|catalog| ("<p/>".to_owned(), catalog.replace("{url}", url))),
            );
        for (body, after_body) in documents {
            let archive = styled_item(&body, &after_body, "");
            let rejected = support::rejections(&archive, Limits::default());
            assert_eq!(rejected, expected, "{body}{after_body}");
        }
    }
}

/// qti/content-packages#Style that content kept as written holds
#[test]
fn a_style_kept_as_written_that_names_a_file_at_another_host_is_rejected() {
    for kept in [
        r#"<div style="background: url(https://other.example/mars)"/>"#,
        r#"<style>@import "https://other.example/mars";</style>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><rect fill="url(https://other.example/mars)" stroke="url(#red)"/></svg>"#,
        r#"<m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:mi style="background: url(https://other.example/mars)">x</m:mi></m:math>"#,
    ] {
        let body = format!(
            r#"<qti-custom-interaction response-identifier="RESPONSE">{kept}</qti-custom-interaction>"#
        );
        assert_eq!(
            support::rejections(&styled_item(&body, "", ""), Limits::default()),
            [
                "item.xml: https://other.example/mars is an absolute URL, and every asset is a file of the package"
            ],
            "{kept}"
        );
    }
}

/// The other markup by which a browser loads a file, which QTI does not
/// allow in content.
#[test]
fn markup_that_loads_a_file_and_names_no_asset_is_rejected() {
    let undeclared = "which the XSD does not declare and is not named data-*";
    for (body, problem) in [
        (
            r#"<p style="background: url(https://other.example/mars.png)">Mars</p>"#,
            format!("p does not allow the attribute style, {undeclared}"),
        ),
        (
            r#"<p background="https://other.example/mars.png">Mars</p>"#,
            format!("p does not allow the attribute background, {undeclared}"),
        ),
        (
            r#"<p><img src="item.css" srcset="https://other.example/mars.png 2x" alt="Mars"/></p>"#,
            format!("img does not allow the attribute srcset, {undeclared}"),
        ),
        (
            r#"<div><style>@import "https://other.example/mars.css";</style></div>"#,
            "style is not allowed here in div".to_owned(),
        ),
        (
            r#"<div><link rel="stylesheet" href="https://other.example/mars.css"/></div>"#,
            "link is not allowed here in div".to_owned(),
        ),
        (
            r#"<p><svg xmlns="http://www.w3.org/2000/svg"><image href="https://other.example/mars.png"/></svg></p>"#,
            "svg is not allowed here in p".to_owned(),
        ),
        (
            r#"<p><input type="image" src="https://other.example/mars.png"/></p>"#,
            "input is not allowed here in p".to_owned(),
        ),
    ] {
        let rejected = support::rejections(&styled_item(body, "", ""), Limits::default());
        let [rejection] = &rejected[..] else {
            panic!("{body} breaks one rule: {rejected:?}");
        };
        assert!(rejection.contains(&problem), "{rejection}");
    }
}

/// qti/content-packages#Stylesheet that marks links to other sites
#[test]
fn a_stylesheet_that_compares_or_shows_a_url_is_read() {
    let css = "a[href^=\"https://\"] { color: red }\n\
               a[href^=\"https://\"]::after { content: \" //other.example\" }\n";
    Package::read(&styled_item("<p/>", "", css), Limits::default())
        .unwrap_or_else(|error| panic!("{error}"));
}

/// qti/content-packages#Stylesheet that loads from another host
#[test]
fn a_stylesheet_that_names_a_file_at_another_host_is_rejected_with_the_url() {
    let css = "@import \"https://fonts.other.example/css\";\n\
               p { background: url(//other.example/mars.png); }\n\
               .orbit { background: url(orbit.png); }\n";
    assert_eq!(
        support::rejections(&styled_item("<p/>", "", css), Limits::default()),
        [
            "item.css: https://fonts.other.example/css is an absolute URL, and every asset is a file of the package",
            "item.css: //other.example/mars.png is an absolute URL, and every asset is a file of the package",
        ]
    );
    let css = "@namespace svg url(http://www.w3.org/2000/svg);\n\
               p { background: url(data:image/gif;base64,R0lGODlhAQABAAAAACw=); }\n";
    Package::read(&styled_item("<p/>", "", css), Limits::default()).expect("the package reads");
}

/// qti/content-packages#Stylesheet written in the URL of an import
#[test]
fn a_stylesheet_that_imports_one_from_a_data_url_is_rejected_with_the_url() {
    // The import inside, in base64, is of https://other.example/mars.css.
    for url in [
        "data:text/css,@import%20'https://other.example/mars.css';",
        "data:text/css;base64,QGltcG9ydCAnaHR0cHM6Ly9vdGhlci5leGFtcGxlL21hcnMuY3NzJzs=",
    ] {
        let css = format!("@import \"{url}\";");
        assert_eq!(
            support::rejections(&styled_item("<p/>", "", &css), Limits::default()),
            [format!(
                "item.css: {url} is an absolute URL, and every asset is a file of the package"
            )]
        );
    }
}

/// qti/content-packages#Stylesheet that names a part of an image
#[test]
fn a_stylesheet_whose_filter_names_a_part_of_an_image_is_rejected_with_the_url() {
    let css = ".halo { filter: url(halo.svg#soft); background: url(planets.svg#mars); }";
    assert_eq!(
        support::rejections(&styled_item("<p/>", "", css), Limits::default()),
        [
            "item.css: halo.svg#soft is a part of an image, which a browser opens as a document that may load from another host; a filter, a mask, or a shape names no part of a file"
        ]
    );
}

/// qti/content-packages#Stylesheet in another encoding
#[test]
fn a_stylesheet_in_another_encoding_is_rejected_with_its_name() {
    // The escape sequence is nothing in ISO-2022-JP, where this is an @import.
    let css = "@charset \"iso-2022-jp\";\n@im\u{1b}(Bport \"https://other.example/css\";";
    assert_eq!(
        support::rejections(&styled_item("<p/>", "", css), Limits::default()),
        ["item.css: the stylesheet declares the encoding iso-2022-jp, and a stylesheet is UTF-8"]
    );
    let css = "@charset \"utf-8\"; p { color: red; }";
    Package::read(&styled_item("<p/>", "", css), Limits::default()).expect("the package reads");
}

/// qti/content-packages#Playlist named as a film
#[test]
fn a_playlist_is_rejected_by_its_first_bytes_or_its_name() {
    let archive = |name: &str, film: &str| {
        let resources = format!(
            r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/><file href="{name}"/></resource>"#
        );
        let body = format!(r#"    <video src="{name}"/>"#);
        support::text_archive(&[
            ("imsmanifest.xml", &support::manifest(&resources)),
            ("item.xml", &support::item("item", "", &body, "")),
            (name, film),
        ])
    };
    let parts = "#EXTINF:9,\nhttps://other.example/mars.ts\n";
    for (name, start) in [
        ("mars.mp4", "#EXTM3U\n"),
        ("mars.mp4", "\u{feff}#EXTM3U\n"),
        ("mars.M3U8", ""),
        ("mars.m3u", ""),
    ] {
        assert_eq!(
            support::rejections(
                &archive(name, &format!("{start}{parts}")),
                Limits::default()
            ),
            [format!(
                "{name}: the file is a playlist, which not every browser plays and which may name \
                 media at another host; a sound or a film is one file"
            )]
        );
    }
    Package::read(&archive("mars.mp4", "a film"), Limits::default()).expect("the package reads");
}

/// qti/content-packages#Value longer than a path
#[test]
fn a_rejection_quotes_the_first_1024_bytes_of_a_value() {
    let resources = r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="items/item.xml"><file href="items/item.xml"/></resource>"#;
    let url = format!("data:image/png;base64,{}", "A".repeat(100_000 - 22));
    let body = format!(r#"    <p><img src="{url}" alt="Mars"/></p>"#);
    let quoted = url.get(..1_024).expect("the URL is longer");
    assert_eq!(
        support::rejections(
            &support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(resources)),
                ("items/item.xml", &support::item("item", "", &body, "")),
            ]),
            Limits::default()
        ),
        [format!(
            "items/item.xml: {quoted}… is an absolute URL, and every asset is a file of the package"
        )]
    );
}

#[test]
fn each_image_candidate_of_a_srcset_resolves_to_a_file_of_its_own() {
    let resources = r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="items/item.xml"><file href="items/item.xml"/><file href="images/mars-640.png"/><file href="images/mars-1280.png"/><file href="images/mars.png"/></resource>"#;
    let body = |srcset: &str| {
        format!(
            r#"    <p><picture><source srcset="{srcset}"/><img src="../images/mars.png" alt="Mars"/></picture></p>"#
        )
    };
    let files = |srcset: &str| {
        support::text_archive(&[
            ("imsmanifest.xml", &support::manifest(resources)),
            (
                "items/item.xml",
                &support::item("item", "", &body(srcset), ""),
            ),
            ("images/mars-640.png", "a picture"),
            ("images/mars-1280.png", "a larger picture"),
            ("images/mars.png", "the picture"),
        ])
    };
    let package = Package::read(
        &files("../images/mars-640.png 640w, ../images/mars-1280.png 1280w"),
        Limits::default(),
    )
    .expect("the package reads");
    assert_eq!(
        hrefs_and_paths(&package.items()["items/item.xml"].assets),
        [
            ("../images/mars-640.png", "images/mars-640.png"),
            ("../images/mars-1280.png", "images/mars-1280.png"),
            ("../images/mars.png", "images/mars.png"),
        ]
    );
    assert_eq!(
        support::rejections(
            &files("../images/mars.png 1x, ../images/mars@2x.png 2x"),
            Limits::default()
        ),
        ["items/item.xml: ../images/mars@2x.png does not resolve to a file of the package"]
    );
}

/// qti/content-packages#Entry named in another normalization form
#[test]
fn an_entry_named_in_another_normalization_form_is_the_file_an_href_names() {
    // The entry spells é as e and a combining acute accent (NFD); the
    // manifest and the item spell it as one character (NFC).
    let resources = "<resource identifier=\"item\" type=\"imsqti_item_xmlv3p0\" href=\"items/item.xml\"><file href=\"items/item.xml\"/><file href=\"images/p\u{e9}tanque.png\"/></resource>";
    let body = "    <p><img src=\"../images/p\u{e9}tanque.png\" alt=\"P\u{e9}tanque\"/></p>";
    let package = support::read(&[
        ("imsmanifest.xml", &support::manifest(resources)),
        ("items/item.xml", &support::item("item", "", body, "")),
        ("images/pe\u{301}tanque.png", "the picture"),
    ]);
    assert_eq!(
        hrefs_and_paths(&package.items()["items/item.xml"].assets),
        [("../images/p\u{e9}tanque.png", "images/p\u{e9}tanque.png")]
    );
}

/// qti/content-packages#Entries whose names differ in case
#[test]
fn entries_whose_names_differ_in_case_are_two_files() {
    let resources = r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/><file href="images/Mars.png"/><file href="images/mars.png"/></resource>"#;
    let body = r#"<p><img src="images/Mars.png" alt="Mars"/><img src="images/mars.png" alt="Its map"/></p>"#;
    let package = support::read(&[
        ("imsmanifest.xml", &support::manifest(resources)),
        ("item.xml", &support::item("item", "", body, "")),
        ("images/Mars.png", "the planet"),
        ("images/mars.png", "its map"),
    ]);
    let shown: Vec<Bytes> = package.items()["item.xml"]
        .assets
        .iter()
        .filter_map(|asset| package.file(asset.path.as_str()))
        .map(provatia_qti_package::PackagedFile::bytes)
        .collect();
    assert_eq!(shown, ["the planet", "its map"]);
}

/// The test of interpretation INT-037 of the conformance suite.
#[test]
fn a_resource_without_an_href_names_its_one_file() {
    let resources = r#"<resource identifier="item" type="imsqti_item_xmlv3p0"><file href="items/item.xml"/><dependency identifierref="rp01"/></resource>
<resource identifier="rp01" type="imsqti_rptemplate_xmlv3p0"><file href="rptemplates/half_credit.xml"/></resource>"#;
    let processing = r#"  <qti-response-processing template="https://example.org/rptemplates/half_credit.xml" template-location="../rptemplates/half_credit.xml"/>
"#;
    let package = support::read(&[
        ("imsmanifest.xml", &support::manifest(resources)),
        (
            "items/item.xml",
            &support::item("item", "", "    <p>Mars</p>", processing),
        ),
        ("rptemplates/half_credit.xml", &half_credit()),
    ]);
    let item = &package.items()["items/item.xml"];
    assert_eq!(item.source.resource.as_str(), "item");
    let template = item.template.as_ref().expect("the item names a template");
    assert_eq!(
        package.templates()[template].source.resource.as_str(),
        "rp01"
    );
}

/// The test of interpretation INT-037 of the conformance suite.
#[test]
fn a_resource_without_an_href_and_with_several_files_names_no_document() {
    let resources = r#"<resource identifier="item" type="imsqti_item_xmlv3p0"><file href="items/item.xml"/><file href="items/notes.txt"/></resource>"#;
    assert_eq!(
        support::rejections(
            &support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(resources)),
                (
                    "items/item.xml",
                    &support::item("item", "", "    <p>Mars</p>", "")
                ),
                ("items/notes.txt", "Mars"),
            ]),
            Limits::default()
        ),
        ["imsmanifest.xml: resource item has no href and declares several files"]
    );
}

#[test]
fn a_section_reference_resolves_against_the_document_that_holds_it() {
    let resources = r#"<resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/></resource>
<resource identifier="inner" type="imsqti_section_xmlv3p0" href="inner/moons.xml"><file href="inner/moons.xml"/></resource>
<resource identifier="outer" type="imsqti_section_xmlv3p0" href="outer/moons.xml"><file href="outer/moons.xml"/></resource>
<resource identifier="inner-phobos" type="imsqti_section_xmlv3p0" href="inner/phobos.xml"><file href="inner/phobos.xml"/></resource>
<resource identifier="outer-phobos" type="imsqti_section_xmlv3p0" href="outer/phobos.xml"><file href="outer/phobos.xml"/></resource>
<resource identifier="phobos" type="imsqti_item_xmlv3p0" href="items/phobos.xml"><file href="items/phobos.xml"/></resource>"#;
    let test = format!(
        r#"<qti-assessment-test {QTI} identifier="t" title="Test">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section-ref identifier="A" href="inner/moons.xml"/>
    <qti-assessment-section-ref identifier="B" href="outer/moons.xml"/>
  </qti-test-part>
</qti-assessment-test>"#
    );
    let section = |identifier: &str, members: &str| {
        format!(
            r#"<qti-assessment-section {QTI} identifier="{identifier}" title="{identifier}" visible="true">{members}</qti-assessment-section>"#
        )
    };
    // Both section documents refer to phobos.xml, each to the one beside
    // it, and both of those hold the item reference I1, which repeats in
    // the test only when each reference resolves against its own document.
    let moons = section(
        "M",
        r#"<qti-assessment-section-ref identifier="M2" href="phobos.xml"/>"#,
    );
    let other = section(
        "N",
        r#"<qti-assessment-section-ref identifier="N2" href="phobos.xml"/>"#,
    );
    let phobos = |identifier| {
        section(
            identifier,
            r#"<qti-assessment-item-ref identifier="I1" href="../items/phobos.xml"/>"#,
        )
    };
    let rejections = support::rejections(
        &support::text_archive(&[
            ("imsmanifest.xml", &support::manifest(resources)),
            ("test.xml", &test),
            ("inner/moons.xml", &moons),
            ("outer/moons.xml", &other),
            ("inner/phobos.xml", &phobos("M2")),
            ("outer/phobos.xml", &phobos("N2")),
            (
                "items/phobos.xml",
                &support::item("phobos", "", "    <p>Phobos</p>", ""),
            ),
        ]),
        Limits::default(),
    );
    assert_eq!(
        rejections,
        [
            "test.xml: 4:5: in the section document outer/phobos.xml that qti-assessment-section-ref B includes, at 1:119: qti-assessment-item-ref has the identifier I1, which the qti-assessment-item-ref at 1:119 of the section document inner/phobos.xml already has; it must be unique in the test and the section documents it includes"
        ]
    );
}

#[test]
fn the_files_the_rubric_blocks_of_a_test_load_resolve_to_files_of_the_package() {
    let mut files = adaptive_package("", &[("tests/images/belt.png", "a picture")]);
    let kuiper = r#"<img src="images/kuiper.png" alt="The Kuiper belt"/>"#;
    let rubric = format!(
        r#"<qti-rubric-block view="candidate"><qti-content-body><p><img src="images/belt.png" alt="The asteroid belt"/>{kuiper}</p></qti-content-body></qti-rubric-block><qti-test-part "#
    );
    files[1].1 = files[1].1.replace("<qti-test-part ", &rubric);
    assert_eq!(
        support::rejections(&support::owned_text_archive(&files), Limits::default()),
        ["tests/test.xml: images/kuiper.png does not resolve to a file of the package"]
    );
    files[1].1 = files[1].1.replace(kuiper, "");
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    assert_eq!(
        hrefs_and_paths(&package.tests()[0].assets),
        [("images/belt.png", "tests/images/belt.png")]
    );
}

#[test]
fn a_file_a_section_rubric_block_or_test_feedback_loads_that_the_package_lacks_is_rejected() {
    let resources = r#"<resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/></resource>
<resource identifier="moons" type="imsqti_section_xmlv3p0" href="sections/moons.xml"><file href="sections/moons.xml"/></resource>
<resource identifier="phobos" type="imsqti_item_xmlv3p0" href="items/phobos.xml"><file href="items/phobos.xml"/></resource>"#;
    let test = format!(
        r#"<qti-assessment-test {QTI} identifier="t" title="Test">
  <qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section-ref identifier="M" href="sections/moons.xml"/>
  </qti-test-part>
  <qti-test-feedback identifier="done" outcome-identifier="LEVEL" access="atEnd" show-hide="show" title="Done"><qti-content-body><p><img src="images/trophy.png" alt="A trophy"/></p></qti-content-body></qti-test-feedback>
</qti-assessment-test>"#
    );
    let moons = format!(
        r#"<qti-assessment-section {QTI} identifier="M" title="Moons" visible="true">
  <qti-rubric-block view="candidate"><qti-content-body><p><img src="../images/phobos.png" alt="Phobos"/></p></qti-content-body></qti-rubric-block>
  <qti-assessment-item-ref identifier="I1" href="../items/phobos.xml"/>
</qti-assessment-section>"#
    );
    assert_eq!(
        support::rejections(
            &support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(resources)),
                ("test.xml", &test),
                ("sections/moons.xml", &moons),
                (
                    "items/phobos.xml",
                    &support::item("phobos", "", "    <p>Phobos</p>", "")
                ),
            ]),
            Limits::default()
        ),
        [
            "sections/moons.xml: ../images/phobos.png does not resolve to a file of the package",
            "test.xml: images/trophy.png does not resolve to a file of the package",
        ]
    );
}

/// The resource of the item `item.xml` with the file `name.css`.
const ITEM_AND_STYLESHEET: &str = r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/><file href="name.css"/></resource>"#;

/// qti/content-packages#Files that begin with a byte order mark
#[test]
fn a_byte_order_mark_is_no_part_of_a_document() {
    let marked = |text: &str| format!("\u{feff}{text}");
    let item = support::item("ada", "", "    <p>Ada Lovelace</p>", "");
    let package = support::read(&[
        (
            "imsmanifest.xml",
            &marked(&support::manifest(ITEM_AND_STYLESHEET)),
        ),
        ("item.xml", &marked(&item)),
        ("name.css", &marked("p { color: red }")),
    ]);
    assert_eq!(package.item("item.xml"), AssessmentItem::read(&item).ok());
}

/// qti/content-packages#Document that declares another encoding
#[test]
fn a_document_that_declares_another_encoding_is_rejected() {
    let item = support::item("ada", "", "    <p>Café</p>", "");
    let archive = support::text_archive(&[
        ("imsmanifest.xml", &support::manifest(ITEM_AND_STYLESHEET)),
        (
            "item.xml",
            &format!(r#"<?xml version="1.0" encoding="ISO-8859-1"?>{item}"#),
        ),
        ("name.css", ""),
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
fn a_document_that_is_not_utf_8_is_rejected() {
    let documents = [
        ("imsmanifest.xml", support::manifest(ITEM_AND_STYLESHEET)),
        (
            "item.xml",
            support::item("ada", "", "    <p>Ada Lovelace</p>", ""),
        ),
    ];
    for (encoded, _) in &documents {
        let files = documents.iter().map(|(path, text)| {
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
        });
        let stylesheet = ("name.css".to_owned(), Vec::new());
        let files: Vec<(String, Vec<u8>)> = files.chain([stylesheet]).collect();
        assert_eq!(
            support::rejections(&support::archive(&files), Limits::default()),
            [format!("{encoded}: the file is not UTF-8")]
        );
    }
}
