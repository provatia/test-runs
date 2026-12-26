use std::io::Cursor;

use bytes::Bytes;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, Identifier,
    OutcomeDeclaration, ResponseProcessing, xml,
};
use provatia_qti_package::{
    FeedbackType, InteractionType, Limits, Manifest, Package, PackageBuilder, PackagePath,
    PackagedFile, QtiMetadata, Resource, ResourceIdentifier, ResourceType, ScoringMode,
    package_path,
};

use crate::support::{self, QTI};

/// The namespace of QTI 3.0.1 documents.
const QTI_NAMESPACE: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/// The package path `name` denotes.
fn path(name: &str) -> PackagePath {
    package_path(name).expect("the name is a package path")
}

/// The document of the item `identifier`, whose body shows the image at
/// `image`.
fn item_with_image(identifier: &str, image: &str) -> Bytes {
    let body = format!(r#"    <p><img src="{image}" alt="Mars"/></p>"#);
    Bytes::from(support::item(identifier, "", &body, ""))
}

/// An image of the SVG format.
fn image() -> Bytes {
    Bytes::from_static(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#)
}

/// The package `builder` builds, read again.
fn written_and_read(builder: &PackageBuilder) -> Package {
    let archive = builder
        .build(Limits::default())
        .expect("the package builds");
    Package::read(&archive, Limits::default()).expect("the package reads")
}

/// qti/content-packages#Written and read again
#[test]
fn a_test_written_as_a_package_reads_back_equal() {
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test {QTI} identifier="planets" title="Planets">
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="../items/mars.xml"/>
      <qti-assessment-item-ref identifier="I2" href="../items/venus.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
    ))
    .expect("the test reads");
    let stimulus = AssessmentStimulus::read(&format!(
        r#"<qti-assessment-stimulus {QTI} identifier="passage" title="The inner planets">
  <qti-stimulus-body><p><img src="../images/mars.svg" alt="Mars"/></p></qti-stimulus-body>
</qti-assessment-stimulus>"#
    ))
    .expect("the stimulus reads");
    let stimulus_ref =
        "  <qti-assessment-stimulus-ref identifier=\"passage\" href=\"../stimuli/passage.xml\"/>\n";
    let mars = AssessmentItem::read(&support::item(
        "mars",
        stimulus_ref,
        r#"    <p><img src="../images/mars.svg" alt="Mars"/></p>"#,
        "",
    ))
    .expect("the item reads");
    let venus = AssessmentItem::read(&support::item(
        "venus",
        "",
        r#"    <p><img src="../images/venus.svg" alt="Venus"/></p>"#,
        "",
    ))
    .expect("the item reads");
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(
            path("tests/planets.xml"),
            ResourceType::Test,
            test.to_xml().into(),
        )
        .typed_file(
            path("items/mars.xml"),
            ResourceType::Item,
            mars.to_xml().into(),
        )
        .typed_file(
            path("items/venus.xml"),
            ResourceType::Item,
            venus.to_xml().into(),
        )
        .typed_file(
            path("stimuli/passage.xml"),
            ResourceType::Stimulus,
            stimulus.to_xml().into(),
        )
        .typed_file(path("images/mars.svg"), ResourceType::WebContent, image())
        .typed_file(path("images/venus.svg"), ResourceType::WebContent, image());

    let package = written_and_read(&builder);
    let [read] = package.tests() else {
        panic!("the package holds one test")
    };
    assert_eq!(read.test, test);
    assert_eq!(package.item("items/mars.xml"), Some(mars));
    assert_eq!(package.item("items/venus.xml"), Some(venus));
    assert_eq!(package.stimulus("stimuli/passage.xml"), Some(stimulus));
    assert_eq!(
        package.file("images/venus.svg").map(PackagedFile::bytes),
        Some(image())
    );
    let dependencies = |resource: &str| -> Vec<String> {
        let resource = package
            .manifest()
            .resources
            .iter()
            .find(|candidate| candidate.identifier.as_str() == resource)
            .expect("the manifest declares the resource");
        resource
            .dependencies
            .iter()
            .map(|dependency| dependency.as_str().to_owned())
            .collect()
    };
    assert_eq!(dependencies("test-1"), ["item-1", "item-2"]);
    assert_eq!(dependencies("item-1"), ["stimulus-1", "file-1"]);
    assert_eq!(dependencies("stimulus-1"), ["file-1"]);
}

/// qti/content-packages#Shared asset
#[test]
fn an_image_two_items_show_is_written_once_and_declared_for_both() {
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(
            path("items/mars.xml"),
            ResourceType::Item,
            item_with_image("mars", "../images/mars.svg"),
        )
        .typed_file(
            path("items/red.xml"),
            ResourceType::Item,
            item_with_image("red", "../images/mars.svg"),
        )
        .typed_file(path("images/mars.svg"), ResourceType::WebContent, image());
    let archive = builder
        .build(Limits::default())
        .expect("the package builds");
    let mut zip = zip::ZipArchive::new(Cursor::new(archive.as_ref())).expect("the archive reads");
    let names: Vec<String> = (0..zip.len())
        .map(|index| {
            let entry = zip.by_index(index).expect("the entry reads");
            entry.name().expect("the name is UTF-8").into_owned()
        })
        .collect();
    let images: Vec<&String> = names
        .iter()
        .filter(|name| name.starts_with("images/"))
        .collect();
    assert_eq!(images, ["images/mars.svg"]);

    let package = Package::read(&archive, Limits::default()).expect("the package reads");
    let resources = &package.manifest().resources;
    let image_resource = resources
        .iter()
        .find(|resource| {
            let paths: Vec<&PackagePath> = resource.files.iter().map(|file| &file.path).collect();
            paths == [&path("images/mars.svg")]
        })
        .expect("a resource declares the image");
    let dependents: Vec<&ResourceIdentifier> = resources
        .iter()
        .filter(|resource| resource.dependencies.contains(&image_resource.identifier))
        .map(|resource| &resource.identifier)
        .collect();
    let items: Vec<&ResourceIdentifier> = ["items/mars.xml", "items/red.xml"]
        .iter()
        .map(|item| &package.items()[*item].source.resource)
        .collect();
    assert_eq!(dependents, items);
}

#[test]
fn an_items_template_and_fragment_and_an_outcome_declaration_are_written() {
    let item = AssessmentItem::read(&support::item(
        "mars",
        "",
        r#"    <xi:include href="../fragments/moons.xml"/>"#,
        r#"  <qti-response-processing template="https://example.org/rptemplates/half-credit.xml" template-location="../rptemplates/half-credit.xml"/>
"#,
    ))
    .expect("the item reads");
    let template = ResponseProcessing::read(&format!(
        r#"<qti-response-processing {QTI}><qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">0.5</qti-base-value></qti-set-outcome-value></qti-response-processing>"#
    ))
    .expect("the template reads");
    let fragment = Bytes::from(format!("<p {QTI}>Mars has two moons.</p>"));
    let default = format!("<qti-default-value {QTI}><qti-value>1</qti-value></qti-default-value>");
    let declaration = |content: &str| {
        format!(
            r#"<qti-outcome-declaration {QTI} identifier="SCORE" cardinality="single" base-type="float">{content}</qti-outcome-declaration>"#
        )
    };
    let including = declaration(
        r#"<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="../fragments/default.xml"/>"#,
    );
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(
            path("items/mars.xml"),
            ResourceType::Item,
            item.to_xml().into(),
        )
        .typed_file(
            path("rptemplates/half-credit.xml"),
            ResourceType::ResponseProcessingTemplate,
            template.to_xml().into(),
        )
        .typed_file(
            path("fragments/moons.xml"),
            ResourceType::Fragment,
            fragment.clone(),
        )
        .typed_file(
            path("fragments/default.xml"),
            ResourceType::Fragment,
            default.clone().into(),
        )
        .typed_file(
            path("outcomes/score.xml"),
            ResourceType::OutcomeDeclaration,
            including.into(),
        );
    let package = written_and_read(&builder);

    let mars = &package.items()["items/mars.xml"];
    assert_eq!(mars.template, Some(path("rptemplates/half-credit.xml")));
    assert_eq!(
        package.templates()["rptemplates/half-credit.xml"].processing,
        template
    );
    assert!(
        package
            .item("items/mars.xml")
            .is_some_and(|mars| mars.to_xml().contains("Mars has two moons.")),
        "the fragment is included"
    );
    assert_eq!(
        package.file("items/mars.xml").map(PackagedFile::bytes),
        Some(Bytes::from(item.to_xml())),
        "the item is written with its inclusion"
    );
    assert_eq!(
        package.file("fragments/moons.xml").map(PackagedFile::bytes),
        Some(fragment)
    );
    let [score] = package.outcome_declarations() else {
        panic!("the package holds one outcome declaration")
    };
    let whole = xml::parse(&declaration(&default)).expect("the declaration parses");
    assert_eq!(
        score.declaration,
        OutcomeDeclaration::read_tree(&whole).expect("the declaration reads")
    );
    let declared = |file: &str| {
        let mut resources = package.manifest().resources.iter();
        let found = resources.find(|resource| resource.main_file() == Some(&path(file)));
        found.expect("the file is declared").clone()
    };
    assert_eq!(
        declared("items/mars.xml").dependencies,
        [
            declared("rptemplates/half-credit.xml").identifier,
            declared("fragments/moons.xml").identifier
        ],
        "the item depends on its template and the fragment it includes"
    );
    assert_eq!(
        declared("outcomes/score.xml").dependencies,
        [declared("fragments/default.xml").identifier]
    );
}

#[test]
fn resources_added_whole_keep_their_type_files_metadata_and_identifier() {
    let manifest = Manifest::read(&support::manifest(
        r#"<resource identifier="half-credit" type="imsqti_resprocessing_xmlv3p0" href="rptemplates/half-credit.xml">
  <metadata><imsqti:qtiMetadata xmlns:imsqti="http://www.imsglobal.org/xsd/imsqti_metadata_v3p0"><imsqti:toolName>Templates</imsqti:toolName></imsqti:qtiMetadata></metadata>
  <file href="rptemplates/half-credit.xml"><metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM"><general><description><string>Half credit</string></description></general></lom></metadata></file>
</resource>
<resource identifier="images" type="webcontent">
  <metadata><imsqti:qtiMetadata xmlns:imsqti="http://www.imsglobal.org/xsd/imsqti_metadata_v3p0"><imsqti:toolName>Images</imsqti:toolName></imsqti:qtiMetadata></metadata>
  <file href="images/mars.svg"/>
  <file href="images/venus.svg"/>
</resource>"#,
    ))
    .expect("the manifest reads");
    let template = Bytes::from(format!(
        "<!-- Half credit -->\n<rp:qti-response-processing xmlns:rp={QTI_NAMESPACE:?}>\n  <rp:qti-set-outcome-value identifier=\"SCORE\"><rp:qti-base-value base-type=\"float\">0.5</rp:qti-base-value></rp:qti-set-outcome-value>\n</rp:qti-response-processing>\n"
    ));
    let item = Bytes::from(support::item(
        "mars",
        "",
        r#"    <p><img src="../images/mars.svg" alt="Mars"/></p>"#,
        r#"  <qti-response-processing template="https://example.org/rptemplates/half-credit.xml" template-location="../rptemplates/half-credit.xml"/>
"#,
    ));
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder.typed_file(path("items/mars.xml"), ResourceType::Item, item.clone());
    for resource in &manifest.resources {
        let bytes = if resource.resource_type == ResourceType::WebContent {
            image()
        } else {
            template.clone()
        };
        let files: Vec<(PackagePath, Bytes)> = resource
            .files
            .iter()
            .map(|file| (file.path.clone(), bytes.clone()))
            .collect();
        builder.resource(resource.clone(), files);
    }
    let package = written_and_read(&builder);

    assert_eq!(
        package.file("items/mars.xml").map(PackagedFile::bytes),
        Some(item),
        "written as given"
    );
    assert_eq!(
        package
            .file("rptemplates/half-credit.xml")
            .map(PackagedFile::bytes),
        Some(template)
    );
    assert_eq!(
        package.items()["items/mars.xml"].template,
        Some(path("rptemplates/half-credit.xml"))
    );
    let declared = &package.manifest().resources;
    let [mars, half_credit, images] = declared.as_slice() else {
        panic!("three resources are declared")
    };
    let mut kept = half_credit.clone();
    kept.dependencies = Vec::new();
    assert_eq!(kept, manifest.resources[0]);
    assert_eq!(images, &manifest.resources[1]);
    assert_eq!(
        mars.dependencies,
        [half_credit.identifier.clone(), images.identifier.clone()],
        "the item depends on the resource that holds its image among others"
    );
}

/// qti/content-packages#File that two resources declare
///
/// One of the two items is then given anew, without the stylesheet, which
/// stays with the other.
#[test]
fn a_stylesheet_two_resources_declare_stays_with_each() {
    let manifest = Manifest::read(&support::manifest(
        r#"<resource identifier="mars" type="imsqti_item_xmlv3p0" href="mars.xml"><file href="mars.xml"/><file href="styles/planets.css"/></resource>
<resource identifier="venus" type="imsqti_item_xmlv3p0" href="venus.xml"><file href="venus.xml"/><file href="styles/planets.css"/></resource>"#,
    ))
    .expect("the manifest reads");
    let item =
        |identifier: &str| Bytes::from(support::item(identifier, "", "    <p>Planet</p>", ""));
    let declared = |package: &Package| -> Vec<(String, usize)> {
        let resources = package.manifest().resources.iter();
        resources
            .map(|resource| {
                (
                    resource.identifier.as_str().to_owned(),
                    resource.files.len(),
                )
            })
            .collect()
    };
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    for resource in &manifest.resources {
        let name = resource.identifier.as_str();
        let files = [
            (path(&format!("{name}.xml")), item(name)),
            (
                path("styles/planets.css"),
                Bytes::from_static(b"p { color: red }"),
            ),
        ];
        builder.resource(resource.clone(), files);
    }
    let both = declared(&written_and_read(&builder));
    assert_eq!(both, [("mars".to_owned(), 2), ("venus".to_owned(), 2)]);

    builder.typed_file(path("venus.xml"), ResourceType::Item, item("venus"));
    let one = declared(&written_and_read(&builder));
    assert_eq!(one, [("mars".to_owned(), 2), ("item-1".to_owned(), 1)]);
}

/// qti/content-packages#Two resources of one identifier
#[test]
fn a_declared_identifier_a_resource_before_it_has_is_numbered_anew() {
    let manifest = Manifest::read(&support::manifest(
        r#"<resource identifier="item-1" type="webcontent" href="images/mars.svg"><file href="images/mars.svg"/></resource>"#,
    ))
    .expect("the manifest reads");
    let [declared] = manifest.resources.as_slice() else {
        panic!("one resource is declared")
    };
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(
            path("items/mars.xml"),
            ResourceType::Item,
            item_with_image("mars", "../images/mars.svg"),
        )
        .resource(declared.clone(), [(path("images/mars.svg"), image())]);
    let mut again = declared.clone();
    again.href = Some(path("images/venus.svg"));
    again.files[0].path = path("images/venus.svg");
    builder.resource(again, [(path("images/venus.svg"), image())]);
    let package = written_and_read(&builder);
    let identifiers: Vec<&str> = package
        .manifest()
        .resources
        .iter()
        .map(|resource| resource.identifier.as_str())
        .collect();
    assert_eq!(identifiers, ["item-2", "item-1", "file-1"]);
}

#[test]
fn a_declared_identifier_the_manifest_has_is_numbered_anew() {
    let manifest = Manifest::read(&support::manifest(
        r#"<resource identifier="planets" type="webcontent" href="images/mars.svg"><file href="images/mars.svg"/></resource>"#,
    ))
    .expect("the manifest reads");
    let [declared] = manifest.resources.as_slice() else {
        panic!("one resource is declared")
    };
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder.resource(declared.clone(), [(path("images/mars.svg"), image())]);
    let package = written_and_read(&builder);
    let identifiers: Vec<&str> = package
        .manifest()
        .resources
        .iter()
        .map(|resource| resource.identifier.as_str())
        .collect();
    assert_eq!(identifiers, ["file-1"]);
}

/// qti/content-packages#Part of a package
#[test]
fn the_dependencies_and_variants_added_with_a_resource_that_name_a_resource_of_the_package_are_kept()
 {
    let variant = |identifier: &str, target: &str| {
        format!(
            r#"<cpx:variant xmlns:cpx="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_extensionv1p2" identifier="{identifier}" identifierref="{target}">
    <cpx:metadata><drd:accessForAllResource xmlns:drd="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0drd_v1p0"><drd:languageOfAdaptation>es</drd:languageOfAdaptation></drd:accessForAllResource></cpx:metadata>
  </cpx:variant>"#
        )
    };
    let manifest = Manifest::read(&support::manifest(&format!(
        r#"<resource identifier="en" type="imsqti_item_xmlv3p0" href="en.xml">
  <file href="en.xml"/>
  <dependency identifierref="glossary"/>
  <dependency identifierref="notes"/>
  {}
  {}
  {}
</resource>
<resource identifier="es" type="imsqti_item_xmlv3p0" href="es.xml"><file href="es.xml"/></resource>
<resource identifier="fr" type="imsqti_item_xmlv3p0" href="fr.xml"><file href="fr.xml"/></resource>
<resource identifier="glossary" type="webcontent" href="glossary.html"><file href="glossary.html"/></resource>
<resource identifier="notes" type="webcontent" href="notes.html"><file href="notes.html"/></resource>"#,
        variant("in-spanish", "es"),
        variant("item-1", "es"),
        variant("in-french", "fr"),
    )))
    .expect("the manifest reads");
    // The glossary is not added, so the dependency on it is left out.
    let [en, es, fr, _glossary, notes] = manifest.resources.as_slice() else {
        panic!("five resources are declared")
    };
    let file = |resource: &Resource, text: String| {
        let path = resource
            .main_file()
            .expect("the resource has a file")
            .clone();
        [(path, Bytes::from(text))]
    };
    let item = |identifier: &str| support::item(identifier, "", "    <p>Mars</p>", "");
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(
            path("mars.xml"),
            ResourceType::Item,
            Bytes::from(item("mars")),
        )
        .resource(en.clone(), file(en, item("en")))
        .resource(es.clone(), file(es, item("es")))
        .resource(notes.clone(), file(notes, "<p>Notes</p>".to_owned()));
    // Two resources added with the identifier fr, so a variant naming fr
    // names neither.
    let mut french = fr.clone();
    french.href = Some(path("fr-ca.xml"));
    french.files[0].path = path("fr-ca.xml");
    builder
        .resource(fr.clone(), file(fr, item("fr")))
        .resource(french.clone(), file(&french, item("fr-ca")));
    let package = written_and_read(&builder);

    let written = &package.manifest().resources;
    let identifiers: Vec<&str> = written
        .iter()
        .map(|resource| resource.identifier.as_str())
        .collect();
    assert_eq!(identifiers, ["en", "es", "fr", "item-1", "item-2", "notes"]);
    assert_eq!(
        written[0].dependencies,
        std::slice::from_ref(&notes.identifier)
    );
    let variants: Vec<(&str, &str)> = written[0]
        .variants
        .iter()
        .map(|variant| (variant.identifier.as_str(), variant.resource.as_str()))
        .collect();
    assert_eq!(
        variants,
        [("in-spanish", "es"), ("variant-1", "es")],
        "a variant whose identifier a resource has is numbered anew"
    );
    assert_eq!(written[0].variants[0], en.variants[0]);
}

#[test]
fn a_test_without_the_items_it_refers_to_is_not_built() {
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test {QTI} identifier="planets" title="Planets">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
    ))
    .expect("the test reads");
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder.typed_file(path("test.xml"), ResourceType::Test, test.to_xml().into());
    let error = builder
        .build(Limits::default())
        .expect_err("the item is missing");
    let rejections: Vec<String> = error.rejections().iter().map(ToString::to_string).collect();
    assert_eq!(
        rejections,
        ["test.xml: item reference I1 names items/mars.xml, which is not an item of the package"]
    );
}

/// qti/content-packages#File its resource does not declare
#[test]
fn a_file_given_with_a_resource_that_does_not_declare_it_is_not_built() {
    let manifest = Manifest::read(&support::manifest(
        r#"<resource identifier="images" type="webcontent"><file href="images/mars.svg"/></resource>"#,
    ))
    .expect("the manifest reads");
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder.resource(
        manifest.resources[0].clone(),
        [
            (path("images/mars.svg"), image()),
            (path("images/mras.svg"), image()),
        ],
    );
    let error = builder
        .build(Limits::default())
        .expect_err("the misspelt file is not declared");
    let rejections: Vec<String> = error.rejections().iter().map(ToString::to_string).collect();
    assert_eq!(
        rejections,
        ["images/mras.svg: the file was given with a resource that does not declare it"]
    );
}

/// qti/content-packages#Written within the caller's limits
#[test]
fn a_package_is_built_within_the_limits_given() {
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(
            path("items/mars.xml"),
            ResourceType::Item,
            item_with_image("mars", "../images/mars.svg"),
        )
        .typed_file(
            path("images/mars.svg"),
            ResourceType::WebContent,
            Bytes::from(vec![0; 5_000]),
        );
    builder
        .build(Limits::default())
        .expect("the package builds within the default limits");
    let rejections = |limits| -> Vec<String> {
        let error = builder.build(limits).expect_err("a limit is passed");
        error.rejections().iter().map(ToString::to_string).collect()
    };
    assert_eq!(
        rejections(Limits {
            file_bytes: 4_999,
            ..Limits::default()
        }),
        ["images/mars.svg: the file expands beyond the limit of 4999 bytes for one file"]
    );
    assert_eq!(
        rejections(Limits {
            entries: 2,
            ..Limits::default()
        }),
        ["the archive holds more than 2 entries"],
        "the manifest is an entry beside the item and the image"
    );
    assert_eq!(
        rejections(Limits {
            package_bytes: 5_500,
            ..Limits::default()
        }),
        ["images/mars.svg: the files expand beyond the limit of 5500 bytes for a package"],
        "the manifest and the image pass the limit"
    );
    assert_eq!(
        rejections(Limits {
            document_memory_bytes: 1_000,
            ..Limits::default()
        }),
        [
            "imsmanifest.xml: reading the documents takes more than the limit of 1000 bytes of \
             memory for a package; split the package into smaller ones"
        ]
    );
}

#[test]
fn a_manifest_states_the_memory_that_reading_it_is_counted_at() {
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder.typed_file(
        path("images/mars.svg"),
        ResourceType::WebContent,
        Bytes::from_static(b"<svg/>"),
    );
    let archive = builder
        .build(Limits::default())
        .expect("the package builds");
    let read = |document_memory_bytes| {
        let limits = Limits {
            document_memory_bytes,
            ..Limits::default()
        };
        Package::read(&archive, limits)
    };
    let package = read(Limits::default().document_memory_bytes).expect("the package reads");
    let bytes = package.manifest().reading_bytes();
    read(bytes).expect("reading takes no more than it states");
    read(bytes - 1).expect_err("reading is counted at no less");
}

#[test]
fn a_template_depends_on_the_fragment_it_includes() {
    let template = format!(
        r#"<qti-response-processing {QTI} xmlns:xi="http://www.w3.org/2001/XInclude"><xi:include href="rule.xml"/></qti-response-processing>"#
    );
    let rule = format!(
        r#"<qti-set-outcome-value {QTI} identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value>"#
    );
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(
            path("template.xml"),
            ResourceType::ResponseProcessingTemplate,
            template.into(),
        )
        .typed_file(path("rule.xml"), ResourceType::Fragment, rule.into());
    let package = written_and_read(&builder);
    let resources = &package.manifest().resources;
    assert_eq!(resources[0].dependencies, [resources[1].identifier.clone()]);
}

#[test]
fn a_resource_that_declares_the_files_of_its_document_does_not_depend_on_itself() {
    let manifest = Manifest::read(&support::manifest(
        r#"<resource identifier="mars" type="imsqti_item_xmlv3p0" href="mars.xml"><file href="mars.xml"/><file href="mars.svg"/></resource>"#,
    ))
    .expect("the manifest reads");
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder.resource(
        manifest.resources[0].clone(),
        [
            (path("mars.xml"), item_with_image("mars", "mars.svg")),
            (path("mars.svg"), image()),
        ],
    );
    let package = written_and_read(&builder);
    let [mars] = package.manifest().resources.as_slice() else {
        panic!("one resource is declared")
    };
    assert_eq!(mars.files, manifest.resources[0].files);
    assert_eq!(mars.dependencies, []);
}

/// The QTI metadata of the resource of the first item in `package`.
fn item_metadata(package: &Package) -> &QtiMetadata {
    package
        .manifest()
        .resources
        .iter()
        .find(|resource| resource.resource_type == ResourceType::Item)
        .and_then(|resource| resource.metadata.as_ref()?.qti.as_ref())
        .expect("the resource of the item has QTI metadata")
}

#[test]
fn the_metadata_of_an_item_states_what_its_document_does() {
    let response = |identifier: &str, correct: &str| {
        format!(
            r#"<qti-response-declaration identifier="{identifier}" cardinality="single" base-type="identifier">{correct}</qti-response-declaration>"#
        )
    };
    let correct = "<qti-correct-response><qti-value>A</qti-value></qti-correct-response>";
    let choice = |response: &str| {
        format!(
            r#"<qti-choice-interaction response-identifier="{response}"><qti-simple-choice identifier="A">Mars</qti-simple-choice></qti-choice-interaction>"#
        )
    };
    let set_correct = r#"<qti-template-processing><qti-set-correct-response identifier="R2"><qti-base-value base-type="identifier">A</qti-base-value></qti-set-correct-response></qti-template-processing>"#;
    let feedback = r#"<qti-feedback-block outcome-identifier="ANSWER" identifier="A" show-hide="show"><qti-content-body><p>Mars.</p></qti-content-body></qti-feedback-block>"#;
    let inline = r#"<p><qti-feedback-inline outcome-identifier="ANSWER" identifier="A" show-hide="show">Mars.</qti-feedback-inline></p>"#;
    let long = "x".repeat(257);
    let metadata = |attributes: &str, content: &str| {
        let item = format!(
            r#"<qti-assessment-item {QTI} identifier="mars" title="Mars" {attributes}>{content}</qti-assessment-item>"#
        );
        let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
        builder.typed_file(path("mars.xml"), ResourceType::Item, item.into());
        item_metadata(&written_and_read(&builder)).clone()
    };

    let nothing = metadata(r#"time-dependent="false""#, "");
    assert_eq!(
        nothing,
        QtiMetadata {
            item_template: Some(false),
            time_dependent: Some(false),
            composite: Some(false),
            feedback_type: Some(FeedbackType::None),
            solution_available: Some(false),
            ..QtiMetadata::default()
        }
    );
    let all = metadata(
        r#"time-dependent="true" adaptive="true" tool-name="Item bank" tool-version="1.0""#,
        &[
            &response("R1", correct),
            &response("R2", ""),
            r#"<qti-outcome-declaration identifier="ANSWER" cardinality="single" base-type="identifier"/>"#,
            r#"<qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="float" external-scored="human"/>"#,
            r#"<qti-outcome-declaration identifier="SPEECH" cardinality="single" base-type="float" external-scored="externalMachine"/>"#,
            set_correct,
            "<qti-item-body>",
            &choice("R1"),
            &choice("R2"),
            feedback,
            "</qti-item-body>",
            r#"<qti-response-processing><qti-set-outcome-value identifier="ANSWER"><qti-variable identifier="R1"/></qti-set-outcome-value></qti-response-processing>"#,
        ]
        .concat(),
    );
    assert_eq!(
        all,
        QtiMetadata {
            item_template: Some(true),
            time_dependent: Some(true),
            composite: Some(true),
            interaction_types: vec![InteractionType::Choice],
            portable_custom_interaction_context: None,
            feedback_type: Some(FeedbackType::Adaptive),
            solution_available: Some(true),
            scoring_modes: vec![
                ScoringMode::Human,
                ScoringMode::ExternalMachine,
                ScoringMode::ResponseProcessing,
            ],
            tool_name: Some("Item bank".to_owned()),
            tool_version: Some("1.0".to_owned()),
            tool_vendor: None,
        }
    );
    let one_answered = metadata(
        &format!(r#"time-dependent="false" tool-name="{long}""#),
        &[
            &response("R1", correct),
            &response("R2", ""),
            r#"<qti-outcome-declaration identifier="ANSWER" cardinality="single" base-type="identifier"/>"#,
            "<qti-item-body>",
            &choice("R1"),
            inline,
            "</qti-item-body>",
        ]
        .concat(),
    );
    assert_eq!(one_answered.solution_available, Some(false));
    assert_eq!(one_answered.composite, Some(false));
    assert_eq!(one_answered.feedback_type, Some(FeedbackType::Nonadaptive));
    assert_eq!(
        one_answered.tool_name, None,
        "the metadata schema admits 256 characters"
    );
}

/// Builds `original` again from its resources, as they are declared.
fn rebuilt(original: &Package) -> Package {
    let manifest = original.manifest();
    let identifier = manifest.identifier.as_str().parse();
    let identifier = identifier.expect("the identifier of a manifest is one");
    let mut builder = PackageBuilder::new(identifier);
    builder.package_metadata(manifest.metadata.clone());
    for resource in &manifest.resources {
        let files = resource.files.iter().map(|file| {
            let held = original
                .file(file.path.as_str())
                .expect("the package holds the file");
            (file.path.clone(), held.bytes())
        });
        builder.resource(resource.clone(), files.collect::<Vec<_>>());
    }
    written_and_read(&builder)
}

/// `metadata` without the elements `original` lacks.
fn without_added(metadata: &QtiMetadata, original: &QtiMetadata) -> QtiMetadata {
    let mut kept = metadata.clone();
    kept.item_template = kept
        .item_template
        .filter(|_| original.item_template.is_some());
    kept.time_dependent = kept
        .time_dependent
        .filter(|_| original.time_dependent.is_some());
    kept.composite = kept.composite.filter(|_| original.composite.is_some());
    kept.feedback_type = kept
        .feedback_type
        .filter(|_| original.feedback_type.is_some());
    kept.solution_available = kept
        .solution_available
        .filter(|_| original.solution_available.is_some());
    kept.tool_name = kept.tool_name.filter(|_| original.tool_name.is_some());
    kept.tool_version = kept
        .tool_version
        .filter(|_| original.tool_version.is_some());
    if original.interaction_types.is_empty() {
        kept.interaction_types.clear();
    }
    if original.scoring_modes.is_empty() {
        kept.scoring_modes.clear();
    }
    kept
}

/// Each package of the public examples that reads, and each of the package
/// fixtures, is built again with the metadata it had, to which only the
/// resources of items gain elements they lacked.
#[test]
fn metadata_a_resource_has_is_written_as_it_was() {
    let mut packages: Vec<Package> = support::package_fixtures()
        .iter()
        .map(|directory| support::read_fixture(directory))
        .collect();
    let fixtures = packages.len();
    packages.extend(support::public_examples());
    // Of the 21 examples, 8 refer to files that they lack, or are not valid
    // QTI 3.0.1.
    assert_eq!(packages.len(), fixtures + 13);
    let mut described = 0;
    for original in &packages {
        let rebuilt = rebuilt(original);
        assert_eq!(rebuilt.manifest().metadata, original.manifest().metadata);
        for before in &original.manifest().resources {
            let after = rebuilt
                .manifest()
                .resources
                .iter()
                .find(|after| after.identifier == before.identifier)
                .expect("the resource is declared again");
            assert_eq!(after.files, before.files);
            let mut metadata = after.metadata.clone().unwrap_or_default();
            let given = before.metadata.clone().unwrap_or_default();
            if before.resource_type == ResourceType::Item {
                let had = given.qti.clone().unwrap_or_default();
                let kept = without_added(&metadata.qti.unwrap_or_default(), &had);
                described += usize::from(given.qti.is_some());
                metadata.qti = given.qti.is_some().then_some(kept);
            }
            assert_eq!(metadata, given, "{}", before.identifier.as_str());
        }
    }
    assert!(described > 5, "{described} items had QTI metadata");
}

#[test]
fn what_external_metadata_states_of_an_item_is_not_stated_again() {
    let fixture = support::repository().join("conformance/fixtures/package/external-metadata");
    let package = rebuilt(&support::read_fixture(&fixture));
    assert_eq!(
        item_metadata(&package),
        &QtiMetadata {
            item_template: Some(false),
            time_dependent: Some(false),
            solution_available: Some(true),
            scoring_modes: vec![ScoringMode::ResponseProcessing],
            ..QtiMetadata::default()
        },
        "the composite, the interaction, and the feedback stand in the external metadata"
    );
}

#[test]
fn a_resource_replaced_leaves_none_of_its_files() {
    let manifest = Manifest::read(&support::manifest(
        r#"<resource identifier="images" type="webcontent"><file href="images/mars.svg"/><file href="images/venus.svg"/></resource>
<resource identifier="venus" type="webcontent"><file href="images/venus.svg"/></resource>"#,
    ))
    .expect("the manifest reads");
    let [images, venus] = manifest.resources.as_slice() else {
        panic!("two resources are declared")
    };
    let held = ["images/mars.svg", "images/venus.svg"].map(|name| (path(name), image()));
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .resource(images.clone(), held)
        .typed_file(path("images/mars.svg"), ResourceType::WebContent, image())
        .resource(venus.clone(), []);
    let error = builder
        .build(Limits::default())
        .expect_err("the bytes of images/venus.svg went with the resource images");
    assert_eq!(
        error.to_string(),
        "imsmanifest.xml: resource venus declares images/venus.svg, which the package does not hold"
    );
}

/// A reader may take one of these characters for white space, for the end of
/// a line, or for a part of the character before it.
#[test]
fn a_file_is_read_by_the_name_it_was_written_with() {
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    let mut names = Vec::new();
    for character in " \u{85}\u{a0}\u{301}\u{2028}\u{3000}\u{feff}\u{10ffff}".chars() {
        let name = path(&format!("{character}mars{character}/{character}"));
        let item = path(&format!("items/{}.xml", names.len()));
        let shown = item_with_image("mars", &format!("../{name}").replace(' ', "%20"));
        builder
            .typed_file(item, ResourceType::Item, shown)
            .typed_file(name.clone(), ResourceType::WebContent, image());
        names.push(name);
    }
    let package = written_and_read(&builder);
    let read: Vec<&PackagePath> = package
        .manifest()
        .resources
        .iter()
        .filter(|resource| resource.resource_type == ResourceType::WebContent)
        .flat_map(|resource| &resource.files)
        .map(|file| &file.path)
        .collect();
    assert_eq!(read, names.iter().collect::<Vec<_>>());
}

#[test]
fn the_content_of_each_package_fixture_is_written_and_read_back_equal() {
    for directory in support::package_fixtures() {
        let fixture = directory.display();
        let original = support::read_fixture(&directory);
        let mut builder = PackageBuilder::new(Identifier::from_static("rewritten"));
        let mut documents = Vec::new();
        for test in original.tests() {
            builder.typed_file(
                test.source.path.clone(),
                ResourceType::Test,
                test.test.to_xml().into(),
            );
            documents.push(&test.source.path);
        }
        for (path, section) in original.sections() {
            builder.typed_file(
                path.clone(),
                ResourceType::Section,
                section.section.to_xml().into(),
            );
            documents.push(path);
        }
        for path in original.items().keys() {
            let item = original
                .item(path.as_str())
                .expect("the package holds the item");
            builder.typed_file(path.clone(), ResourceType::Item, item.to_xml().into());
            documents.push(path);
        }
        for path in original.stimuli().keys() {
            let stimulus = original
                .stimulus(path.as_str())
                .expect("the package holds the stimulus");
            builder.typed_file(
                path.clone(),
                ResourceType::Stimulus,
                stimulus.to_xml().into(),
            );
            documents.push(path);
        }
        let others = original
            .manifest()
            .resources
            .iter()
            .flat_map(|resource| &resource.files)
            .map(|file| &file.path);
        for other in others.filter(|path| !documents.contains(path)) {
            let file = original
                .file(other.as_str())
                .expect("the package holds the file");
            let resource_type = if original.lti_links().contains_key(other) {
                ResourceType::BasicLti
            } else {
                ResourceType::WebContent
            };
            builder.typed_file(other.clone(), resource_type, file.bytes());
        }
        let package = written_and_read(&builder);
        let tests = |package: &Package| -> Vec<AssessmentTest> {
            package
                .tests()
                .iter()
                .map(|test| test.test.clone())
                .collect()
        };
        assert_eq!(tests(&package), tests(&original), "{fixture}");
        let sections = |package: &Package| -> Vec<AssessmentSection> {
            package
                .sections()
                .values()
                .map(|section| section.section.clone())
                .collect()
        };
        assert_eq!(sections(&package), sections(&original), "{fixture}");
        let items = |package: &Package| -> Vec<AssessmentItem> {
            package
                .items()
                .keys()
                .filter_map(|path| package.item(path.as_str()))
                .collect()
        };
        assert_eq!(items(&package), items(&original), "{fixture}");
        let stimuli = |package: &Package| -> Vec<AssessmentStimulus> {
            package
                .stimuli()
                .keys()
                .filter_map(|path| package.stimulus(path.as_str()))
                .collect()
        };
        assert_eq!(stimuli(&package), stimuli(&original), "{fixture}");
    }
}
