//! The content a delivery accepts: the features refused, each with where it is
//! used, and those delivered.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::deliveries::{create, deliveries, imported, package_of_items};
use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, TEST_TYPE, item, item_of, item_ref, package, processed_item_of,
    processed_item_package, section, section_ref, test,
};
use crate::support::{CandidateAttempt, SCOPES, Tenant};

/// An item with the QTI identifier `identifier` whose body holds, on line
/// 6 at column 5, a `qti-custom-interaction`.
fn custom_interaction_item(identifier: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="Orbit" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <p>Draw the orbit of Mars.</p>
    <qti-custom-interaction response-identifier="RESPONSE" xmlns:v="urn:example:vendor"><v:canvas width="400"/></qti-custom-interaction>
  </qti-item-body>
</qti-assessment-item>
"#
    )
}

/// A choice item with the QTI identifier `identifier` whose response
/// processing sets `SCORE`, on line 12 at column 7, by a
/// `qti-custom-operator`.
fn custom_operator_item(identifier: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="Red planet" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-custom-operator class="org.example.Orbit"><qti-variable identifier="RESPONSE"/></qti-custom-operator>
    </qti-set-outcome-value>
  </qti-response-processing>
</qti-assessment-item>
"#
    )
}

/// Imports `package` for a tenant of its own, whose delivery of the test it
/// holds is refused as content the kernel does not deliver, and leaves none;
/// returns the test and the problem.
async fn refused(package: &[(String, Vec<u8>)]) -> (String, Value) {
    let (tenant, test) = imported(package).await;
    let response = create(&tenant, &test, &json!({})).await;
    let answered = (response.status, response.code());
    let expected = (
        StatusCode::UNPROCESSABLE_ENTITY,
        json!("content_not_deliverable"),
    );
    assert_eq!(answered, expected);
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
    (test, response.json())
}

/// kernel/deliveries#Test without items
#[tokio::test]
async fn a_test_whose_only_section_references_no_item_is_refused() {
    let item_references = r#"<qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>"#;
    let (_, problem) = refused(&provatia_service_testing::content::edited(
        "test.xml",
        item_references,
        "",
    ))
    .await;
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("no item")),
        "{problem}"
    );
}

/// kernel/deliveries#Response pattern beyond the runtime's bounds
#[tokio::test]
async fn a_test_whose_item_has_a_pattern_longer_than_the_runtime_compiles_is_refused() {
    let mask = "a".repeat(1_025);
    let (test, problem) = refused(&package_of_items(&[
        item("q1", "Red planet", None),
        item_of(
            "q3",
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>"#,
            &format!(
                r#"<p>Spell the name: <qti-text-entry-interaction response-identifier="RESPONSE" pattern-mask="{mask}"/></p>"#
            ),
        ),
    ]))
    .await;
    let detail = problem["detail"]
        .as_str()
        .expect("the problem has a detail");
    assert!(
        detail.contains(&test)
            && detail.contains("item I2 is not run")
            && detail.contains(&format!(
                "does not compile the pattern {mask}: the pattern is longer than 1024 characters"
            )),
        "{problem}"
    );
}

/// The declarations, the body, and the response processing of an item that
/// maps a circle at 50% across and down the image `source`, its radius 10%,
/// to 1. The item declares no size of the image: in the 160 pixels of
/// `mars.png`, the circle holds the points within 16 pixels of (80, 80).
fn centre_of(source: &str) -> [String; 3] {
    [
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point">
             <qti-area-mapping default-value="0">
               <qti-area-map-entry shape="circle" coords="50%,50%,10%" mapped-value="1"/>
             </qti-area-mapping>
           </qti-response-declaration>
           <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#
            .to_owned(),
        format!(
            r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
                 <qti-prompt>Mark the centre of the planet.</qti-prompt>
                 <img src="{source}" alt="A rust-coloured planet"/>
               </qti-select-point-interaction>"#
        ),
        r#"<qti-set-outcome-value identifier="SCORE">
             <qti-map-response-point identifier="RESPONSE"/>
           </qti-set-outcome-value>"#
            .to_owned(),
    ]
}

/// The score of `attempt`, of the item [`centre_of`] an image, for `point`.
async fn score_of(attempt: &CandidateAttempt, point: [i32; 2]) -> Value {
    attempt.item().await;
    let answer = json!({ "RESPONSE": { "base": { "point": point } } });
    let saved = attempt.save_responses("I1", "save-1", 0, &answer).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    attempt.submit("I1", 1).await;
    attempt.end().await;
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let result = attempt.tenant.client.get(&path).await.json();
    result["items"][0]["outcomes"]["SCORE"]["base"]["float"].clone()
}

/// The percentages of an area mapping are resolved in the size of the
/// image's file, which its import records.
#[tokio::test]
async fn an_area_mapping_in_percentages_of_an_image_scores_in_the_size_of_its_file() {
    let [declarations, body, processing] = centre_of("../images/mars.png");
    let package = processed_item_package(&declarations, &body, &processing);
    for (point, score) in [([90, 90], 1.0), ([80, 97], 0.0)] {
        let attempt = CandidateAttempt::start_of_package(&package).await;
        assert_eq!(score_of(&attempt, point).await, json!(score), "{point:?}");
    }
}

/// An asset uploaded through the API is identified by its content as one
/// a package brings is: a PNG image at a path with no extension, declared
/// as `application/octet-stream`, gives the size in which the
/// percentages of an area mapping resolve.
#[tokio::test]
async fn an_uploaded_image_gives_its_size_to_an_area_mapping_in_percentages() {
    let tenant = Tenant::new(&SCOPES).await;
    let attempt = CandidateAttempt::start_of_test(tenant, async |tenant| {
        let client = &tenant.client;
        let root = client.create_root().await;
        let image = provatia_service_testing::content::file("images/mars.png");
        let uploaded = client
            .upload(
                &root,
                "images/planet",
                "application/octet-stream",
                &image,
                None,
            )
            .await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
        let [declarations, body, processing] = centre_of("../images/planet");
        let item = processed_item_of("centre", &declarations, &body, &processing);
        client
            .create_content(&root, "items/centre.xml", &item, None)
            .await
            .created_id();
        let test = test("centre", &item_ref("I1", "items/centre.xml"));
        client
            .create_content(&root, "test.xml", &test, None)
            .await
            .created_id()
    })
    .await;
    assert_eq!(score_of(&attempt, [90, 90]).await, json!(1.0));
}

/// kernel/deliveries#Vendor-defined interaction
/// kernel/deliveries#Vendor-defined operator
/// kernel/deliveries#Selection by a vendor's algorithm
#[tokio::test]
async fn a_test_is_refused_naming_each_use_of_what_a_vendor_defines_in_each_document() {
    let items = [
        ("q1", item("q1", "Red planet", None)),
        ("q2", custom_interaction_item("q2")),
        ("q4", custom_operator_item("q4")),
        ("q7", custom_interaction_item("q7")),
    ];
    let mut members =
        r#"<qti-selection select="1" xmlns:v="urn:example:vendor" v:strategy="balanced"/>"#
            .to_owned();
    for (identifier, _) in &items {
        members += &item_ref(identifier, &format!("items/{identifier}.xml"));
    }
    members += &section_ref("M", "sections/moons.xml");
    let moons = r#"<qti-pre-condition><qti-custom-operator class="org.example.Orbit"/></qti-pre-condition>
  <qti-assessment-item-ref identifier="q8" href="../items/q1.xml"/>"#;
    let mut resources = vec![
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &members)),
        (
            SECTION_TYPE,
            "sections/moons.xml".to_owned(),
            section("M", "Moons", moons),
        ),
    ];
    for (identifier, text) in items {
        resources.push((ITEM_TYPE, format!("items/{identifier}.xml"), text));
    }

    let (_, problem) = refused(&package(&resources)).await;

    let uses = [
        ("test.xml", 4, 7, "the test planets", "qti-selection"),
        (
            "items/q2.xml",
            6,
            5,
            "the item q2",
            "qti-custom-interaction",
        ),
        ("items/q4.xml", 12, 7, "the item q4", "qti-custom-operator"),
        (
            "items/q7.xml",
            6,
            5,
            "the item q7",
            "qti-custom-interaction",
        ),
        (
            "sections/moons.xml",
            2,
            22,
            "the section M",
            "qti-custom-operator",
        ),
    ]
    .map(|(file, line, column, holder, element)| {
        json!({
            "file": file,
            "line": line,
            "column": column,
            "detail": format!("{holder} uses a {element} whose behaviour a vendor defines"),
        })
    });
    assert_eq!(problem["errors"], json!(uses));
}

/// kernel/deliveries#Test using elective features
#[tokio::test]
async fn a_test_with_a_portable_custom_interaction_a_templated_item_and_branch_rules_is_delivered()
{
    let portable = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="q2" title="Survey" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
  <qti-item-body>
    <qti-portable-custom-interaction response-identifier="RESPONSE" module="likert"
        custom-interaction-type-identifier="urn:fdc:example.org:2026:pci:likert">
      <qti-interaction-modules>
        <qti-interaction-module id="likert" primary-path="modules/likert.js"/>
      </qti-interaction-modules>
      <qti-interaction-markup/>
    </qti-portable-custom-interaction>
  </qti-item-body>
</qti-assessment-item>
"#;
    let templated = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="q3" title="Sum" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="A" cardinality="single" base-type="integer"/>
  <qti-template-processing>
    <qti-set-template-value identifier="A"><qti-random-integer min="1" max="9"/></qti-set-template-value>
    <qti-set-correct-response identifier="RESPONSE"><qti-variable identifier="A"/></qti-set-correct-response>
  </qti-template-processing>
  <qti-item-body>
    <p>Write <qti-printed-variable identifier="A"/>. <qti-text-entry-interaction response-identifier="RESPONSE"/></p>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>
"#;
    let references = format!(
        r#"<qti-assessment-item-ref identifier="q1" href="items/q1.xml">
        <qti-branch-rule target="q3"><qti-base-value base-type="boolean">true</qti-base-value></qti-branch-rule>
      </qti-assessment-item-ref>
      {}{}"#,
        item_ref("q2", "items/q2.xml"),
        item_ref("q3", "items/q3.xml")
    );
    let (tenant, test) = imported(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &references),
        ),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", None),
        ),
        (ITEM_TYPE, "items/q2.xml".to_owned(), portable.to_owned()),
        (ITEM_TYPE, "items/q3.xml".to_owned(), templated.to_owned()),
        (
            "webcontent",
            "modules/likert.js".to_owned(),
            "define([], function () { return {}; });\n".to_owned(),
        ),
    ]))
    .await;
    let created = create(&tenant, &test, &json!({})).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
}

#[tokio::test]
async fn a_test_whose_two_references_share_one_item_file_is_delivered() {
    let (tenant, test) = imported(&provatia_service_testing::content::edited(
        "test.xml",
        r#"identifier="I2" href="items/item-2.xml""#,
        r#"identifier="I2" href="items/item-1.xml""#,
    ))
    .await;
    let created = create(&tenant, &test, &json!({})).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
}
