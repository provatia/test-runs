//! Exporting a test version, or a set of item versions, as a content
//! package that holds each document as stored, with the assets of its root
//! declared as imported.

use axum::body::Bytes;
use provatia_qti_package::{
    InteractionType, Limits, Package, PackagePath, PackagedFile, QtiMetadata, Resource,
    ResourceMetadata, ResourceType, ScoringMode, write_template_rules,
};
use provatia_service_testing::content::revised;
use provatia_service_testing::validate_against_schema;
use reqwest::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::support::documents::{
    ITEM_TYPE, STIMULUS_TYPE, TEMPLATE_TYPE, half_credit, item, item_ref, package, stimulus, test,
};
use crate::support::{Checked, Tenant, TenantClient};

/// The bytes of the largest package an import takes.
const MAX_PACKAGE_BYTES: usize = 128 * 1024 * 1024;

/// The scopes of the tests of this module.
const SCOPES: [&str; 2] = ["content:read", "content:write"];

/// The QTI metadata of a resource, naming the tool that wrote it.
fn qti_metadata(tool: &str) -> String {
    format!(
        r#"<metadata><imsqti:qtiMetadata xmlns:imsqti="http://www.imsglobal.org/xsd/imsqti_metadata_v3p0"><imsqti:toolName>{tool}</imsqti:toolName></imsqti:qtiMetadata></metadata>"#
    )
}

/// The manifest of [`handwritten_package`], in which the resources and a
/// file carry metadata, and the resource of the images without an `href`
/// has a variant, a resource of the images with Spanish labels.
fn handwritten_manifest() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="planets-package">
  <metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata>
  <organizations/>
  <resources>
    <resource identifier="planets-test" type="imsqti_test_xmlv3p0" href="test.xml">
      <file href="test.xml"/>
      <dependency identifierref="half"/>
    </resource>
    <resource identifier="half" type="imsqti_item_xmlv3p0" href="items/half.xml">
      {item_metadata}
      <file href="items/half.xml"><metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM"><general><description><string>Red planet</string></description></general></lom></metadata></file>
    </resource>
    <resource identifier="half-credit" type="imsqti_resprocessing_xmlv3p0" href="rptemplates/half-credit.xml">
      {template_metadata}
      <file href="rptemplates/half-credit.xml"/>
    </resource>
    <resource identifier="score" type="imsqti_outcomes_xmlv3p0" href="outcomes/score.xml">
      {outcome_metadata}
      <file href="outcomes/score.xml"/>
    </resource>
    <resource identifier="images" type="webcontent">
      {image_metadata}
      <file href="images/mars.svg"/>
      <file href="images/venus.svg"/>
      <cpx:variant xmlns:cpx="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_extensionv1p2" identifier="images-in-spanish" identifierref="images-es">
        <cpx:metadata><drd:accessForAllResource xmlns:drd="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0drd_v1p0"><drd:languageOfAdaptation>es</drd:languageOfAdaptation></drd:accessForAllResource></cpx:metadata>
      </cpx:variant>
    </resource>
    <resource identifier="images-es" type="webcontent">
      <file href="images/es/mars.svg"/>
      <file href="images/es/venus.svg"/>
    </resource>
  </resources>
</manifest>
"#,
        item_metadata = qti_metadata("Item bank"),
        template_metadata = qti_metadata("Templates"),
        outcome_metadata = qti_metadata("Outcomes"),
        image_metadata = qti_metadata("Images"),
    )
}

/// The files of a package written by hand: a test whose item is scored by a
/// template of type `imsqti_resprocessing_xmlv3p0` and shows an image of a
/// resource of two files without an `href`, beside an outcome declaration
/// resource. The documents hold comments, namespace prefixes, and whitespace
/// that no model writes.
fn handwritten_package() -> Vec<(String, Vec<u8>)> {
    let manifest = handwritten_manifest();
    let test = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- The planets, one item. -->
<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="half-test" title="Planets">
    <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
        <qti-assessment-section identifier="S1" title="Planets" visible="true">
            <qti-assessment-item-ref identifier="I1" href="items/half.xml"/>
        </qti-assessment-section>
    </qti-test-part>
</qti-assessment-test>
"#;
    let half = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- Scored half by the template of the package. -->
<qti:qti-assessment-item xmlns:qti="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                         identifier="half" title="Red planet" time-dependent="false">
  <qti:qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti:qti-correct-response><qti:qti-value>ChoiceB</qti:qti-value></qti:qti-correct-response>
  </qti:qti-response-declaration>
  <qti:qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti:qti-item-body>
    <qti:p><qti:img src="../images/mars.svg" alt="Mars"/></qti:p>
    <qti:qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti:qti-simple-choice identifier="ChoiceA">Venus</qti:qti-simple-choice>
      <qti:qti-simple-choice identifier="ChoiceB">Mars</qti:qti-simple-choice>
    </qti:qti-choice-interaction>
  </qti:qti-item-body>
  <qti:qti-response-processing template="https://example.org/rptemplates/half-credit.xml"
                               template-location="../rptemplates/half-credit.xml"/>
</qti:qti-assessment-item>
"#;
    let template = r#"<!-- Half credit, whatever the response. -->
<rp:qti-response-processing xmlns:rp="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
  <rp:qti-set-outcome-value identifier="SCORE">
    <rp:qti-base-value base-type="float">0.5</rp:qti-base-value>
  </rp:qti-set-outcome-value>
</rp:qti-response-processing>
"#;
    let score = r#"<!-- The score of the test. -->
<qti-outcome-declaration xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="SCORE" cardinality="single" base-type="float" normal-maximum="1"/>
"#;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
    [
        ("imsmanifest.xml", manifest.as_str()),
        ("test.xml", test),
        ("items/half.xml", half),
        ("rptemplates/half-credit.xml", template),
        ("outcomes/score.xml", score),
        ("images/mars.svg", svg),
        ("images/venus.svg", svg),
        ("images/es/mars.svg", svg),
        ("images/es/venus.svg", svg),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
    .collect()
}

/// Imports the package of `files` as `client`, returning what the import
/// created.
async fn import(client: &TenantClient, files: &[(String, Vec<u8>)]) -> Value {
    let import = client.import(files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    import.json()
}

/// POSTs `body` to the export endpoint.
async fn export(client: &TenantClient, body: &Value) -> Checked {
    client.post_json("/v1/exports", body, None).await
}

/// The package an export answered with.
fn exported(response: &Checked) -> Package {
    assert_eq!(
        (response.status, response.content_type()),
        (StatusCode::OK, "application/zip"),
        "{}",
        response.text()
    );
    Package::read(&Bytes::copy_from_slice(response.body()), Limits::default())
        .expect("the export is a package")
}

/// The resources of `package`, by identifier, each without the dependencies
/// building a package finds, and of an item's QTI metadata, which building
/// completes, only the tool that [`handwritten_manifest`] names.
fn declared(package: &Package) -> Vec<Resource> {
    let mut resources: Vec<Resource> = package
        .manifest()
        .resources
        .iter()
        .map(|resource| {
            let mut resource = resource.clone();
            resource.dependencies.clear();
            if let Some(mut metadata) = resource.metadata.take() {
                let tool_name = metadata.qti.and_then(|qti| qti.tool_name);
                metadata.qti = tool_name.map(|tool_name| QtiMetadata {
                    tool_name: Some(tool_name),
                    ..QtiMetadata::default()
                });
                resource.metadata = (metadata != ResourceMetadata::default()).then_some(metadata);
            }
            resource
        })
        .collect();
    resources.sort_by(|one, other| one.identifier.cmp(&other.identifier));
    resources
}

/// The document the root of `import` holds at `path`, as stored.
async fn stored_document(client: &TenantClient, import: &Value, path: &str) -> String {
    let root = import["root"].as_str().expect("the import names its root");
    client.root_file(root, path).await.text().to_owned()
}

/// kernel/content-repository#Export of a test version
#[tokio::test]
async fn an_exported_test_version_holds_each_file_as_imported_and_imports_equivalent() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let files = handwritten_package();
    let imported = Package::read(
        &Bytes::from(provatia_service_testing::content::archive(&files)),
        Limits::default(),
    )
    .expect("the package reads");
    let import = import(client, &files).await;
    let test_id = import["tests"][0]["id"].clone();

    let response = export(client, &json!({ "test": test_id, "test_version": 1 })).await;
    let package = exported(&response);
    assert_eq!(package.manifest().identifier.as_str(), "planets-package");
    assert_eq!(package.manifest().metadata, imported.manifest().metadata);
    let template = &imported.templates()["rptemplates/half-credit.xml"].processing;
    for (path, bytes) in files.iter().filter(|(path, _)| path != "imsmanifest.xml") {
        let text = std::str::from_utf8(bytes).expect("the file is text");
        let expected = match path.as_str() {
            "items/half.xml" => write_template_rules(text, template).expect("the item reads"),
            _ => text.to_owned(),
        };
        let exported = package.file(path).map(PackagedFile::bytes);
        assert_eq!(exported.as_deref(), Some(expected.as_bytes()), "{path}");
    }
    assert_eq!(
        declared(&package),
        declared(&imported),
        "each resource is declared as imported"
    );

    let other = Tenant::new(&SCOPES).await;
    let reimport = other.client.import_archive(response.body().to_vec()).await;
    assert_eq!(reimport.status, StatusCode::CREATED, "{}", reimport.text());
    let reimport = reimport.json();
    for path in ["test.xml", "items/half.xml"] {
        let original = stored_document(client, &import, path).await;
        let copy = stored_document(&other.client, &reimport, path).await;
        assert_eq!(copy, original, "{path} is stored alike from the export");
    }
}

/// kernel/content-repository#Files that are neither content nor shown
#[tokio::test]
async fn the_files_of_every_other_resource_type_are_imported_and_exported_as_declared() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let mut resources = vec![(ITEM_TYPE, "q1.xml".to_owned(), item("q1", "Mars", None))];
    let lom = r#"<lom xmlns="http://ltsc.ieee.org/xsd/LOM"/>"#;
    for (resource_type, path, text) in [
        (
            "associatedcontent/learning-application-resource",
            "a.mp3",
            "",
        ),
        ("controlfile", "b.txt", ""),
        ("resourcemetadata/xml", "c.xml", lom),
        ("resourceextmetadata/xml", "d.xml", lom),
        ("qtiusagedata/xml", "e.xml", "<usageData/>"),
        ("pls", "f.pls", "<lexicon/>"),
        ("css2", "g.css", "p { color: red }"),
        ("css3", "h.css", ""),
        ("extension", "i", ""),
        ("imsqti_fragment_xmlv3p0", "j.xml", "<p>Mars</p>"),
        (TEMPLATE_TYPE, "k.xml", &half_credit()),
    ] {
        resources.push((resource_type, path.to_owned(), text.to_owned()));
    }
    let files = package(&resources);
    let archive = Bytes::from(provatia_service_testing::content::archive(&files));
    let sent = Package::read(&archive, Limits::default()).expect("the package reads");
    let import = import(client, &files).await;
    let assets = import["assets"].as_array().expect("the import has assets");
    let assets: Vec<&Value> = assets.iter().map(|asset| &asset["path"]).collect();
    assert_eq!(
        assets,
        [
            "a.mp3", "b.txt", "c.xml", "d.xml", "e.xml", "f.pls", "g.css", "h.css", "i", "j.xml",
            "k.xml"
        ]
    );
    let items = json!({ "items": [{ "item": import["items"][0]["id"], "version": 1 }] });
    let package = exported(&export(client, &items).await);
    assert_eq!(declared(&package), declared(&sent));
}

#[tokio::test]
async fn an_item_whose_file_another_resource_declares_is_exported_by_its_own_resource() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let manifest = r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="planets"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources><resource identifier="planets-test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/><file href="items/q1.xml"/></resource><resource identifier="q1" type="imsqti_item_xmlv3p0" href="items/q1.xml"><file href="items/q1.xml"/></resource></resources></manifest>"#;
    let files: Vec<(String, Vec<u8>)> = [
        ("imsmanifest.xml", manifest.to_owned()),
        ("test.xml", test("planets", &item_ref("I1", "items/q1.xml"))),
        ("items/q1.xml", item("q1", "Mars", None)),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.into_bytes()))
    .collect();
    let import = import(client, &files).await;

    let test_id = import["tests"][0]["id"].clone();
    let response = export(client, &json!({ "test": test_id, "test_version": 1 })).await;
    let package = exported(&response);
    let q1 = package
        .manifest()
        .resources
        .iter()
        .find(|resource| resource.identifier.as_str() == "q1")
        .expect("the item's resource is declared");
    let files: Vec<&str> = q1.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(files, ["items/q1.xml"]);
}

/// The QTI metadata an export of version 1 of `item` gives its resource.
async fn exported_metadata(client: &TenantClient, item: &Value) -> QtiMetadata {
    let response = export(
        client,
        &json!({ "items": [{ "item": item, "version": 1 }] }),
    )
    .await;
    let package = exported(&response);
    let resources = &package.manifest().resources;
    resources
        .iter()
        .find(|resource| resource.resource_type == ResourceType::Item)
        .and_then(|resource| resource.metadata.as_ref()?.qti.clone())
        .expect("the resource of the item has QTI metadata")
}

/// kernel/content-repository#Item of two interactions
#[tokio::test]
async fn an_export_states_what_the_document_of_an_item_holds() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let document = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets" time-dependent="false">
  <qti-response-declaration identifier="WORD" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>H1</qti-value></qti-correct-response></qti-response-declaration>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>A</qti-value></qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-hottext-interaction response-identifier="WORD"><p><qti-hottext identifier="H1">Mars</qti-hottext> is red.</p></qti-hottext-interaction>
    <qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">Two moons</qti-simple-choice><qti-simple-choice identifier="B">One moon</qti-simple-choice></qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#;
    let created = client
        .create_content(&root, "planets.xml", document, None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());

    let metadata = exported_metadata(client, &json!(created.created_id())).await;
    assert_eq!(
        metadata.interaction_types,
        [InteractionType::Hottext, InteractionType::Choice]
    );
    assert_eq!(metadata.composite, Some(true));
    assert_eq!(metadata.solution_available, Some(true));
    assert_eq!(metadata.scoring_modes, [ScoringMode::ResponseProcessing]);
}

/// kernel/content-repository#Metadata of an import
#[tokio::test]
async fn an_export_keeps_the_metadata_of_an_import_and_adds_what_it_lacks() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let mut files = handwritten_package();
    let (_, manifest) = &mut files[0];
    let text = String::from_utf8(std::mem::take(manifest)).expect("the manifest is text");
    let stated = "<imsqti:solutionAvailable>false</imsqti:solutionAvailable>";
    let tool = "<imsqti:toolName>Item bank<";
    assert!(text.contains(tool), "the manifest states the tool");
    *manifest = text.replace(tool, &format!("{stated}{tool}")).into_bytes();
    let import = import(client, &files).await;

    let metadata = exported_metadata(client, &import["items"][0]["id"]).await;
    assert_eq!(metadata.solution_available, Some(false), "as imported");
    assert_eq!(metadata.tool_name.as_deref(), Some("Item bank"));
    assert_eq!(metadata.composite, Some(false), "as the document has it");
    assert_eq!(metadata.interaction_types, [InteractionType::Choice]);
}

#[tokio::test]
async fn a_version_created_through_the_api_in_an_imported_root_is_exported_as_its_own() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let import = import(client, &handwritten_package()).await;
    let root = import["root"].as_str().expect("the import names its root");
    let item_id = import["items"][0]["id"]
        .as_str()
        .expect("the import holds an item");
    let revised = client
        .create_version(
            item_id,
            root,
            "items/revised.xml",
            &item("half", "Red planet, revised", None),
            None,
        )
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());

    let response = export(
        client,
        &json!({ "items": [{ "item": item_id, "version": 2 }] }),
    )
    .await;
    let package = exported(&response);
    assert_eq!(
        package.manifest().identifier.as_str(),
        "half",
        "a version the import did not store does not take the package's identity"
    );
    let revised = package
        .manifest()
        .resources
        .iter()
        .find(|resource| resource.main_file().map(PackagePath::as_str) == Some("items/revised.xml"))
        .expect("the version is declared");
    let tool = |resource: &Resource| resource.metadata.as_ref()?.qti.as_ref()?.tool_name.clone();
    assert_eq!(tool(revised), None, "no imported metadata describes it");

    let added = client
        .create_content(root, "items/venus.xml", &item("venus", "Venus", None), None)
        .await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.text());
    let venus = added.created_id();
    let both =
        json!({ "items": [{ "item": item_id, "version": 1 }, { "item": venus, "version": 1 }] });
    let response = export(client, &both).await;
    let package = exported(&response);
    assert_eq!(
        package.manifest().identifier.as_str(),
        "half",
        "the package's identity names only versions it stored"
    );
    assert!(
        package.file("items/half.xml").is_some() && package.file("items/venus.xml").is_some(),
        "both items are exported"
    );
}

/// The LOM metadata of a classification by `purpose` as `entry`.
fn classified(purpose: &str, entry: &str) -> String {
    format!(
        "<classification><purpose><source>LOMv1.0</source><value>{purpose}</value></purpose><taxonPath><taxon><entry><string language=\"en\">{entry}</string></entry></taxon></taxonPath></classification>"
    )
}

/// The package of [`handwritten_package`], whose item also carries LOM
/// metadata of `classifications`.
fn classified_package(classifications: &str) -> Vec<(String, Vec<u8>)> {
    let lom = format!(
        r#"</imsqti:qtiMetadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM"><general><description><string>Red planet</string></description></general>{classifications}<rights><description><string>Free</string></description></rights></lom></metadata>"#
    );
    let mut files = handwritten_package();
    let manifest = handwritten_manifest().replacen("</imsqti:qtiMetadata></metadata>", &lom, 1);
    files[0].1 = manifest.into_bytes();
    files
}

/// The topic of the item of `import`, read by `client`.
async fn topic(client: &TenantClient, import: &Value) -> Value {
    let id = import["items"][0]["id"].as_str().expect("an item");
    client.get(&format!("/v1/content/{id}")).await.json()["topic"].clone()
}

/// The metadata of the resource of the first item in `package`, whose
/// manifest is valid.
fn item_metadata(package: &Package) -> Option<ResourceMetadata> {
    let manifest = package.file("imsmanifest.xml").map(PackagedFile::bytes);
    let manifest = String::from_utf8_lossy(&manifest.expect("a manifest")).into_owned();
    validate_against_schema("imsqtiv3p0_imscpv1p2_v1p0.xsd", &manifest);
    let item = declared(package)
        .into_iter()
        .find(|resource| resource.resource_type == ResourceType::Item);
    item.expect("the package declares an item").metadata
}

/// kernel/content-repository#Topic exported and imported
#[tokio::test]
async fn the_topic_of_an_item_is_exported_and_imported_with_it() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let mut items = Vec::new();
    let spelled = "Toa\u{301}n & ratios";
    for (name, topic) in [("q1", json!(spelled)), ("q2", Value::Null)] {
        let path = format!("{name}.xml");
        let created = client
            .create_content(&root, &path, &item(name, name, None), None)
            .await;
        let id = created.created_id();
        let given = client
            .merge_patch(&format!("/v1/content/{id}"), &json!({ "topic": topic }))
            .await;
        assert_eq!(given.status, StatusCode::OK, "{}", given.text());
        items.push(json!({ "item": id, "version": 1 }));
    }
    let response = export(client, &json!({ "items": items })).await;
    let package = exported(&response);
    let without = declared(&package)
        .into_iter()
        .filter(|resource| {
            resource
                .metadata
                .as_ref()
                .is_none_or(|metadata| metadata.lom.is_none())
        })
        .count();
    assert_eq!(without, 1, "an item without a topic states none");
    item_metadata(&package);

    let other = Tenant::new(&SCOPES).await;
    let reimport = other.client.import_archive(response.body().to_vec()).await;
    assert_eq!(reimport.status, StatusCode::CREATED, "{}", reimport.text());
    let listed = other.client.get("/v1/content?kind=item").await.json();
    let topics: Vec<Value> = listed["data"]
        .as_array()
        .expect("a page has data")
        .iter()
        .map(|item| json!([item["qti_identifier"], item["topic"]]))
        .collect();
    assert_eq!(
        topics,
        [json!(["q1", spelled]), json!(["q2", null])],
        "a topic keeps its spelling"
    );
}

/// kernel/content-repository#Import of an item that has a topic
#[tokio::test]
async fn an_import_gives_a_topic_to_an_item_without_one_and_changes_no_other() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let level = classified("educational level", "Grade 6");
    let fractions =
        classified_package(&format!("{level}{}", classified("discipline", "Fractions")));
    let first = import(client, &classified_package(&level)).await;
    assert_eq!(topic(client, &first).await, Value::Null);
    let id = first["items"][0]["id"].as_str().expect("an item");
    let path = format!("/v1/content/{id}");
    let given = client
        .merge_patch(&path, &json!({ "topic": "Ratios" }))
        .await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.text());

    let second = import(client, &revised(fractions.clone())).await;
    let read = client.get(&path).await.json();
    assert_eq!(
        (&read["version"], &read["topic"]),
        (&json!(2), &json!("Ratios"))
    );
    let listed = client.get("/v1/topics").await.json();
    assert_eq!(listed["data"], json!([{ "topic": "Ratios" }]));

    let items = json!({ "items": [{ "item": id, "version": 2 }] });
    let replaced = item_metadata(&exported(&export(client, &items).await));
    let replaced = format!("{replaced:?}");
    for kept in ["Item bank", "Red planet", "Grade 6", "Ratios", "Free"] {
        assert!(replaced.contains(kept), "{kept} is not in {replaced}");
    }
    assert!(!replaced.contains("Fractions"), "{replaced}");

    client.merge_patch(&path, &json!({ "topic": null })).await;
    let third = import(client, &fractions).await;
    assert_eq!(topic(client, &third).await, "Fractions");
    assert_eq!(second["items"][0]["id"], third["items"][0]["id"]);
    let items = json!({ "items": [{ "item": id, "version": 3 }] });
    let unchanged = exported(&export(client, &items).await);
    let imported = provatia_service_testing::content::archive(&fractions);
    let imported = Package::read(&Bytes::from(imported), Limits::default()).expect("a package");
    assert_eq!(item_metadata(&unchanged), item_metadata(&imported));
}

/// kernel/content-repository#Export of 1,000 item versions
#[tokio::test]
async fn a_thousand_item_versions_are_exported_in_one_package_and_no_more() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let resources: Vec<_> = (0..1_000)
        .map(|number| {
            let document = item(&format!("q{number}"), "Mars", None);
            (ITEM_TYPE, format!("items/q{number}.xml"), document)
        })
        .collect();
    let imported = import(client, &package(&resources)).await;
    let items = imported["items"].as_array().expect("the items");
    let mut set: Vec<Value> = items
        .iter()
        .map(|item| json!({ "item": item["id"], "version": 1 }))
        .collect();

    let package = exported(&export(client, &json!({ "items": set })).await);

    assert_eq!(package.items().len(), 1_000);
    set.push(set[0].clone());
    let refused = export(client, &json!({ "items": set })).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json()["errors"],
        json!([{ "field": "/items", "detail": "must be an array of 1 to 1000 objects" }]),
        "the one member at fault"
    );
}

#[tokio::test]
async fn item_versions_are_exported_and_versions_at_one_path_of_an_export_are_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let mut items = Vec::new();
    let mut roots = Vec::new();
    for (identifier, title) in [("mars", "Mars"), ("venus", "Venus")] {
        let root = client.create_root().await;
        let response = client
            .create_content(
                &root,
                "items/planet.xml",
                &item(identifier, title, None),
                None,
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED);
        items.push(response.json()["id"].clone());
        roots.push(root);
    }
    let mars = items[0].as_str().expect("the item has an identifier");
    let revised = client
        .create_version(
            mars,
            &roots[0],
            "items/planet.xml",
            &item("mars", "Mars, revised", None),
            None,
        )
        .await;
    assert_eq!(revised.status, StatusCode::CREATED);
    let one = export(
        client,
        &json!({ "items": [{ "item": items[0], "version": 1 }] }),
    )
    .await;
    let package = exported(&one);
    assert_eq!(
        package.file("items/planet.xml").map(PackagedFile::bytes),
        Some(Bytes::from(item("mars", "Mars", None))),
        "an item created through the API is exported as submitted"
    );

    for both in [
        json!({ "items": [{ "item": items[0], "version": 1 }, { "item": items[1], "version": 1 }] }),
        json!({ "items": [{ "item": items[0], "version": 1 }, { "item": items[0], "version": 2 }] }),
    ] {
        let refused = export(client, &both).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{both}"
        );
    }
    for body in [
        json!({ "items": [{ "item": items[0], "version": 3 }] }),
        json!({ "items": [] }),
        json!({ "test": "tst_01m92px12yf8qvgv88322cfnjs" }),
        json!({ "test": "tst_01m92px12yf8qvgv88322cfnjs", "test_version": 1 }),
    ] {
        let response = export(client, &body).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{body}"
        );
    }
}

/// kernel/content-repository#Export of questions about one passage
/// kernel/content-repository#Export of an item whose stimulus is deleted
#[tokio::test]
async fn items_are_exported_with_the_stimulus_they_refer_to() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let about = |identifier: &str| {
        let item = item(identifier, identifier, Some("../stimuli/passage.xml"));
        (ITEM_TYPE, format!("items/{identifier}.xml"), item)
    };
    let passage = stimulus("passage", "The red planet");
    let imported = import(
        client,
        &package(&[
            (STIMULUS_TYPE, "stimuli/passage.xml".to_owned(), passage),
            ("webcontent", "images/mars.png".to_owned(), String::new()),
            about("mars"),
            about("moons"),
        ]),
    )
    .await;
    let versions: Vec<Value> = imported["items"]
        .as_array()
        .expect("the import lists its items")
        .iter()
        .map(|item| json!({ "item": item["id"], "version": 1 }))
        .collect();
    for count in 1..=2 {
        let response = export(client, &json!({ "items": versions[..count] })).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.text());
        let other = Tenant::new(&SCOPES).await;
        let copy = other.client.import_archive(response.body().to_vec()).await;
        assert_eq!(copy.status, StatusCode::CREATED, "{}", copy.text());
        let copy = copy.json();
        let held = |kind: &str| copy[kind].as_array().map(Vec::len);
        assert_eq!((held("items"), held("stimuli")), (Some(count), Some(1)));
    }

    // Only earlier versions refer to the passage once it is deleted.
    let root = imported["root"]
        .as_str()
        .expect("the import names its root");
    for (version, identifier) in versions.iter().zip(["mars", "moons"]) {
        let id = version["item"].as_str().expect("its id");
        let path = format!("items/{identifier}.xml");
        let later = item(identifier, identifier, None);
        let stored = client.create_version(id, root, &path, &later, None).await;
        assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    }
    let passage = imported["stimuli"][0]["id"].as_str().expect("its id");
    let deleted = client.delete(&format!("/v1/content/{passage}")).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
    let refused = export(client, &json!({ "items": versions[..1] })).await;
    assert_invalid_request(&refused);
    assert_eq!(
        refused.json()["errors"],
        json!([{
            "field": "/items",
            "detail": "holds the item at items/mars.xml, whose stimulus reference passage names ../stimuli/passage.xml, which is not a stimulus of the root",
        }])
    );
}

/// kernel/content-repository#Export of roots holding one file at one path
#[tokio::test]
async fn roots_holding_the_same_file_at_one_path_are_exported_with_it_once() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let logo = |fill: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" fill="{fill}"/>"#);
    let mut items = Vec::new();
    for (identifier, title, fill) in [
        ("mars", "Mars", "red"),
        ("venus", "Venus", "red"),
        ("jupiter", "Jupiter", "orange"),
    ] {
        let imported = import(
            client,
            &package(&[
                (
                    ITEM_TYPE,
                    format!("items/{identifier}.xml"),
                    item(identifier, title, None),
                ),
                ("webcontent", "images/logo.svg".to_owned(), logo(fill)),
            ]),
        )
        .await;
        items.push(imported["items"][0]["id"].clone());
    }
    let shared = export(
        client,
        &json!({ "items": [{ "item": items[0], "version": 1 }, { "item": items[1], "version": 1 }] }),
    )
    .await;
    let package = exported(&shared);
    assert_eq!(
        package.file("images/logo.svg").map(PackagedFile::bytes),
        Some(Bytes::from(logo("red")))
    );
    let refused = export(
        client,
        &json!({ "items": [{ "item": items[0], "version": 1 }, { "item": items[2], "version": 1 }] }),
    )
    .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(
        refused.json()["errors"],
        json!([{
            "field": "/items",
            "detail": "holds the item mars at items/mars.xml and the item jupiter at items/jupiter.xml, whose roots have different files at images/logo.svg, and a package holds one file at a path",
        }])
    );
}

/// Asserts that `response` refuses an export with `invalid_request`.
fn assert_invalid_request(response: &Checked) {
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
        "{}",
        response.text()
    );
}

/// The keys of the asset objects of the installation's object store.
async fn asset_objects(tenant: &Tenant) -> Vec<String> {
    let objects: Vec<String> = tenant
        .stored_objects()
        .await
        .into_iter()
        .filter(|key| key.contains("/objects/"))
        .collect();
    assert!(!objects.is_empty(), "the import stored its assets");
    objects
}

/// kernel/content-repository#Export whose files exceed the package size
///
/// The assets' recorded sizes exceed the package size and their objects
/// are removed: an export that read one would fail for the missing object.
#[tokio::test]
async fn an_export_whose_files_exceed_the_package_size_is_refused_before_any_asset_is_read() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let import = import(client, &handwritten_package()).await;
    let size = i64::try_from(MAX_PACKAGE_BYTES).expect("the size fits in 64 bits") + 1;
    // Assets beyond the package size take longer to import than a test may.
    sqlx::query("UPDATE assets SET size = $1")
        .bind(size)
        .execute(&tenant.database())
        .await
        .expect("the assets' sizes are recorded");
    for object in asset_objects(&tenant).await {
        tenant.delete_object(&object).await;
    }
    let body = json!({ "test": import["tests"][0]["id"], "test_version": 1 });
    assert_invalid_request(&export(client, &body).await);
}

/// kernel/content-repository#Export longer than an import takes
///
/// The objects of `images/mars.svg` and `images/venus.svg`, assets no
/// other path shares, are replaced by random bytes, which no compression
/// shortens, each within the size of one file of a package and together
/// longer than an import takes, while their recorded sizes stay those of
/// the imported files, so that the files' sizes are within the package
/// size and the package written is not.
#[tokio::test]
async fn an_export_whose_package_is_longer_than_an_import_takes_is_refused() {
    const REPLACED: [&str; 2] = ["images/mars.svg", "images/venus.svg"];
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let mut files = handwritten_package();
    for (path, bytes) in &mut files {
        if REPLACED.contains(&path.as_str()) {
            bytes.extend_from_slice(format!("<!-- {path} -->").as_bytes());
        }
    }
    let import = import(client, &files).await;
    let stored = asset_objects(&tenant).await;
    for path in REPLACED {
        let object: Uuid = sqlx::query_scalar("SELECT object_id FROM assets WHERE path = $1")
            .bind(path)
            .fetch_one(&tenant.database())
            .await
            .expect("the asset is stored");
        let object = stored
            .iter()
            .find(|key| key.ends_with(&object.to_string()))
            .expect("the asset's object is stored");
        let mut random = vec![0; MAX_PACKAGE_BYTES / 2 + 1];
        getrandom::fill(&mut random).expect("the operating system supplies random bytes");
        tenant.store_object(object, &random).await;
    }
    let body = json!({ "test": import["tests"][0]["id"], "test_version": 1 });
    assert_invalid_request(&export(client, &body).await);
}

/// kernel/content-repository#Export of a file that no package may hold
///
/// No request stores such a file, so the test writes it in the place of one
/// that is stored.
#[tokio::test]
async fn an_export_that_no_package_can_hold_is_refused_naming_the_file() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let files = package(&[
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Mars", None),
        ),
        ("webcontent", "film.mp4".to_owned(), "film".to_owned()),
    ]);
    let import = import(client, &files).await;
    for object in asset_objects(&tenant).await {
        tenant.store_object(&object, b"#EXTM3U").await;
    }
    let body = json!({ "items": [{ "item": import["items"][0]["id"], "version": 1 }] });
    let response = export(client, &body).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        response.text()
    );
    assert_eq!(response.json()["errors"][0]["file"], "film.mp4");
}

/// kernel/content-repository#Export whose documents take too much memory
///
/// The item's text counts six times in the memory, and once more among the
/// files of the export, which hold it expanded. No request stores an item as
/// long, so the test writes it in the place of one that is stored.
#[tokio::test]
async fn an_export_whose_documents_take_too_much_memory_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let document = item("q1", "Red planet", None);
    let files = package(&[(ITEM_TYPE, "items/q1.xml".to_owned(), document.clone())]);
    let import = import(client, &files).await;
    let text = format!("<qti-item-body><p>{}</p>", "a".repeat(41_000_000));
    sqlx::query("UPDATE content_versions SET document = $1")
        .bind(document.replace("<qti-item-body>", &text))
        .execute(&tenant.database())
        .await
        .expect("the document is replaced");
    let body = json!({ "items": [{ "item": import["items"][0]["id"], "version": 1 }] });
    let response = export(client, &body).await;
    assert_invalid_request(&response);
    assert!(
        response.text().contains("bytes of memory for a package"),
        "{}",
        response.text()
    );
}
