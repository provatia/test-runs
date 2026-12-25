use provatia_qti::{AssessmentItem, ExtensionNode, Identifier, xml};
use provatia_qti_package::{
    Limits, MANIFEST, MAX_MANIFEST_NODES, Manifest, Package, PackageBuilder, PackageSchema,
    PortableCustomInteractionContext, QtiMetadata, ResourceType, package_path,
};

use crate::support::{self, CURRICULUM_STANDARDS};

/// The manifest of the package `archive` holds, as written.
fn written_manifest(archive: &bytes::Bytes) -> bytes::Bytes {
    let package = Package::read(archive, Limits::default()).expect("the written package reads");
    package
        .file(MANIFEST)
        .expect("the package holds its manifest")
        .bytes()
}

/// Validates the manifest of `archive`, a written package, against the QTI
/// 3 content package manifest XSD.
fn validate_manifest(archive: &bytes::Bytes) {
    let manifest = written_manifest(archive);
    let manifest = std::str::from_utf8(&manifest).expect("a manifest is written in UTF-8");
    provatia_service_testing::validate_against_schema("imsqtiv3p0_imscpv1p2_v1p0.xsd", manifest);
}

/// The text of a manifest whose metadata holds `metadata` after its schema
/// and whose one item resource, `item.xml`, holds `item_metadata`, and its
/// file `file_metadata`.
fn manifest(metadata: &str, item_metadata: &str, file_metadata: &str) -> String {
    format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1"
    xmlns:imsqti="http://www.imsglobal.org/xsd/imsqti_metadata_v3p0"
    xmlns:imsmd="http://ltsc.ieee.org/xsd/LOM" identifier="package">
  <metadata>
    <schema>QTI Item Bank</schema>
    <schemaversion>3.0.0</schemaversion>
{metadata}
  </metadata>
  <organizations/>
  <resources>
    <resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml">
      <metadata>
{item_metadata}
      </metadata>
      <file href="item.xml"><metadata>{file_metadata}</metadata></file>
    </resource>
  </resources>
</manifest>"#
    )
}

/// The package of an item whose manifest is `manifest`, read once and read
/// again once written.
fn read_and_written(manifest: &str) -> (Package, Package) {
    let package = support::read(&[
        ("imsmanifest.xml", manifest),
        (
            "item.xml",
            &support::item("item", "", "    <p>Mars</p>", ""),
        ),
    ]);
    let written = Package::read(
        &package.write().expect("the package is written"),
        Limits::default(),
    )
    .expect("the written package reads");
    (package, written)
}

/// qti/content-packages#Uninterpreted metadata
#[test]
fn lom_metadata_of_the_manifest_of_a_resource_and_of_a_file_is_written_back_as_read() {
    let lom = r#"    <imsmd:lom>
      <imsmd:general>
        <imsmd:title><imsmd:string language="en">The planets</imsmd:string></imsmd:title>
      </imsmd:general>
    </imsmd:lom>"#;
    let (package, written) = read_and_written(&manifest(lom, lom, lom));
    assert_eq!(written.manifest(), package.manifest());
    let metadata = &written.manifest().metadata;
    assert_eq!(metadata.schema, PackageSchema::QtiItemBank);
    assert_eq!(
        metadata.lom.as_ref().map(|element| element.name.as_str()),
        Some("lom")
    );
    let item = written.manifest().resources[0].metadata.as_ref();
    assert_eq!(
        item.and_then(|metadata| metadata.lom.clone()),
        metadata.lom.clone()
    );
    let file = written.manifest().resources[0].files[0].metadata.as_ref();
    assert_eq!(
        file.map(|metadata| metadata.elements.clone()),
        metadata.lom.clone().map(|lom| vec![lom])
    );
}

/// The QTI metadata of the item resource of a manifest whose resource
/// metadata is `item_metadata`.
fn read_qti_metadata(item_metadata: &str) -> Result<Option<QtiMetadata>, String> {
    let manifest =
        Manifest::read(&manifest("", item_metadata, "")).map_err(|error| error.to_string())?;
    Ok(manifest.resources[0]
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.qti.clone()))
}

#[test]
fn qti_metadata_values_are_read_as_the_types_of_its_schema_define_them() {
    let tool = "\u{e9}".repeat(256);
    let item_metadata = format!(
        "<imsqti:qtiMetadata>
           <imsqti:composite>0</imsqti:composite>
           <imsqti:portableCustomInteractionContext>
             <imsqti:interactionKind>drag
and drop</imsqti:interactionKind>
           </imsqti:portableCustomInteractionContext>
           <imsqti:toolName>{tool}</imsqti:toolName>
         </imsqti:qtiMetadata>"
    );
    assert_eq!(
        read_qti_metadata(&item_metadata),
        Ok(Some(QtiMetadata {
            composite: Some(false),
            portable_custom_interaction_context: Some(PortableCustomInteractionContext {
                custom_type_identifier: None,
                interaction_kind: Some("drag and drop".to_owned()),
            }),
            tool_name: Some(tool),
            ..QtiMetadata::default()
        })),
        "xs:boolean, xs:normalizedString, and 256 characters of String256DType"
    );
}

#[test]
fn qti_metadata_that_its_schema_does_not_admit_is_rejected_where_it_is() {
    let item_metadata = "<imsqti:qtiMetadata>Mars
           <imsqti:portableCustomInteractionContext>Phobos
             <imsqti:interactionKind>slider</imsqti:interactionKind>
             <imsqti:customTypeIdentifier>urn:example:orbit</imsqti:customTypeIdentifier>
           </imsqti:portableCustomInteractionContext>
         </imsqti:qtiMetadata>";
    assert_eq!(
        read_qti_metadata(item_metadata),
        Err([
            "13:21: imsqti:qtiMetadata holds elements only, not text",
            "14:53: imsqti:portableCustomInteractionContext holds elements only, not text",
            "16:14: imsqti:customTypeIdentifier is not allowed here in imsqti:portableCustomInteractionContext",
        ]
        .join("\n"))
    );
}

#[test]
fn every_manifest_written_validates_against_the_content_package_schema() {
    let mut archives = Vec::new();
    for directory in support::package_fixtures() {
        let package = support::read_fixture(&directory);
        archives.push(package.write().expect("the package is written"));
    }
    let lom = "    <imsmd:lom><imsmd:general/></imsmd:lom>";
    let item_metadata = format!(
        "        <imsqti:qtiMetadata><imsqti:composite>false</imsqti:composite></imsqti:qtiMetadata>\n        {CURRICULUM_STANDARDS}\n{lom}"
    );
    let (_, written) = read_and_written(&manifest(lom, &item_metadata, lom));
    archives.push(written.write().expect("the package is written"));
    let item = AssessmentItem::read(&support::item("mars", "", "    <p>Mars</p>", ""))
        .expect("the item reads");
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder.typed_file(
        package_path("items/mars.xml").expect("a package path"),
        ResourceType::Item,
        item.to_xml().into(),
    );
    archives.push(
        builder
            .build(Limits::default())
            .expect("the package builds")
            .write()
            .expect("the package is written"),
    );
    for archive in &archives {
        validate_manifest(archive);
    }
}

/// qti/content-packages#File name that a URI cannot hold
#[test]
fn a_file_name_that_a_uri_cannot_hold_is_encoded_in_the_manifest() {
    let mut builder = PackageBuilder::new(Identifier::from_static("maps"));
    builder.typed_file(
        package_path("images/map [1].png").expect("a package path"),
        ResourceType::WebContent,
        bytes::Bytes::from_static(b"a map"),
    );
    let archive = builder
        .build(Limits::default())
        .expect("the package builds")
        .write()
        .expect("the package is written");
    let manifest = written_manifest(&archive);
    let manifest = std::str::from_utf8(&manifest).expect("a manifest is written in UTF-8");
    assert!(
        manifest.contains(r#"<file href="images/map%20%5B1%5D.png"/>"#),
        "{manifest}"
    );
    validate_manifest(&archive);
}

/// The text of a manifest of the items `en.xml` and `es.xml` whose resource
/// `en` declares the variant `in-spanish`, whose `identifierref` is
/// `target`.
fn manifest_with_variant(target: &str) -> String {
    format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1"
    xmlns:cpx="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_extensionv1p2"
    xmlns:drd="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0drd_v1p0" identifier="package">
  {}
  <organizations/>
  <resources>
    <resource identifier="en" type="imsqti_item_xmlv3p0" href="en.xml">
      <file href="en.xml"/>
      <cpx:variant identifier="in-spanish" identifierref="{target}">
        <cpx:metadata><drd:accessForAllResource><drd:languageOfAdaptation>es</drd:languageOfAdaptation></drd:accessForAllResource></cpx:metadata>
      </cpx:variant>
    </resource>
    <resource identifier="es" type="imsqti_item_xmlv3p0" href="es.xml"><file href="es.xml"/></resource>
  </resources>
</manifest>"#,
        support::METADATA
    )
}

/// The files of a package whose manifest is `manifest`, of the items
/// `en.xml` and `es.xml`.
fn variant_files(manifest: &str) -> Vec<(&'static str, String)> {
    vec![
        ("imsmanifest.xml", manifest.to_owned()),
        ("en.xml", support::item("en", "", "    <p>Mars</p>", "")),
        ("es.xml", support::item("es", "", "    <p>Marte</p>", "")),
    ]
}

/// qti/content-packages#Variant
#[test]
fn a_variant_is_read_with_its_metadata() {
    let files = variant_files(&manifest_with_variant("es"));
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect();
    let package = support::read(&files);
    let [variant] = package.manifest().resources[0].variants.as_slice() else {
        panic!("the resource en has one variant")
    };
    assert_eq!(
        (variant.identifier.as_str(), variant.resource.as_str()),
        ("in-spanish", "es")
    );
    let language = &variant.access_for_all.content[0];
    assert!(
        matches!(
            language,
            ExtensionNode::Element(element)
                if element.name == "languageOfAdaptation"
                    && element.content == [ExtensionNode::Text("es".to_owned())]
        ),
        "{language:?}"
    );
}

/// qti/content-packages#Variant of no resource
#[test]
fn a_variant_of_no_resource_is_rejected() {
    let files = variant_files(&manifest_with_variant("fr"));
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect();
    assert_eq!(
        support::rejections(&support::text_archive(&files), Limits::default()),
        [
            "imsmanifest.xml: variant in-spanish of resource en names fr, which the manifest does not declare"
        ]
    );
}

/// qti/content-packages#Manifest of the version QTI 3.0.1
///
/// The test of interpretation INT-092 of the conformance suite.
#[test]
fn the_manifests_of_the_public_examples_that_name_version_3_0_1_read() {
    for example in ["QTI3_BPIG_Examples", "QTI3_BeginnersGuide_Examples"] {
        let path = support::repository().join(format!(
            "conformance/sources/qti-examples/{example}/imsmanifest.xml"
        ));
        let text = std::fs::read_to_string(path).expect("the example is fetched");
        assert!(text.contains("<schemaversion>3.0.1</schemaversion>"));
        let manifest = Manifest::read(&text).unwrap_or_else(|error| panic!("{example}: {error}"));
        assert!(manifest.resources.len() > 1, "{example}");
    }
    let later = manifest("", "", "").replace(">3.0.0<", ">3.0.1<");
    assert!(later.contains("<schemaversion>3.0.1</schemaversion>"));
    let package = support::read(&[
        (MANIFEST, &later),
        ("item.xml", &support::item("mars", "", "<p>Mars</p>", "")),
    ]);
    validate_manifest(&package.write().expect("the package is written"));
}

/// The `href`s of a manifest are of the type `xs:anyURI`, whose whitespace
/// collapses.
#[test]
fn whitespace_around_an_href_is_no_part_of_it() {
    let manifest = support::manifest(
        r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href=" item.xml"><file href="item.xml "/></resource>"#,
    );
    let item = support::item("mars", "", "    <p>Mars</p>", "");
    let package = support::read(&[("imsmanifest.xml", &manifest), ("item.xml", &item)]);
    assert!(package.items().contains_key("item.xml"));
}

/// qti/content-packages#Manifest larger than a document may be
#[test]
fn a_manifest_holds_more_elements_than_a_document_and_no_more_than_its_limit() {
    let manifest = |elements: usize| {
        let lom = format!(
            r#"<metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM">{}</lom></metadata>"#,
            "<a/>".repeat(elements)
        );
        support::manifest(&format!(
            r#"<resource identifier="r" type="webcontent">{lom}<file href="a"/></resource>"#
        ))
    };
    assert!(xml::parse(&manifest(110_000)).is_err());
    assert!(Manifest::read(&manifest(110_000)).is_ok());
    let error = Manifest::read(&manifest(MAX_MANIFEST_NODES + 1)).expect_err("it is too large");
    assert!(
        error
            .to_string()
            .ends_with("the document has more than 1000000 elements and attributes"),
        "{error}"
    );
}
