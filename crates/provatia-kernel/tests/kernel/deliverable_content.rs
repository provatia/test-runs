//! The content a delivery accepts: the features refused, each with where it is
//! used, and those delivered.

use reqwest::StatusCode;
use serde_json::json;

use crate::deliveries::{deliveries, imported, package_of_items};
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

/// kernel/deliveries#Test without items
#[tokio::test]
async fn a_test_whose_only_section_references_no_item_is_refused() {
    let item_references = r#"<qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>"#;
    let (tenant, test) = imported(&provatia_service_testing::content::edited(
        "test.xml",
        item_references,
        "",
    ))
    .await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response.code(), "content_not_deliverable");
    let problem = response.json();
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("no item")),
        "{problem}"
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/deliveries#Response pattern beyond the runtime's bounds
#[tokio::test]
async fn a_test_whose_item_has_a_pattern_longer_than_the_runtime_compiles_is_refused() {
    let mask = "a".repeat(1_025);
    let (tenant, test) = imported(&package_of_items(&[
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
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("content_not_deliverable")
        )
    );
    let problem = response.json();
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
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// An area mapping in percentages of an image whose item declares no size
/// is resolved in the size of the image's file, which its import records:
/// a circle at 50% across and down, its radius 10% of the 160 pixels of
/// `mars.png`, holds the points within 16 pixels of (80, 80).
#[tokio::test]
async fn an_area_mapping_in_percentages_of_an_image_scores_in_the_size_of_its_file() {
    for (point, score) in [([90, 90], 1.0), ([80, 97], 0.0)] {
        let attempt = CandidateAttempt::start_of_package(&processed_item_package(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point">
                 <qti-area-mapping default-value="0">
                   <qti-area-map-entry shape="circle" coords="50%,50%,10%" mapped-value="1"/>
                 </qti-area-mapping>
               </qti-response-declaration>
               <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#,
            r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
                 <qti-prompt>Mark the centre of the planet.</qti-prompt>
                 <img src="../images/mars.png" alt="A rust-coloured planet"/>
               </qti-select-point-interaction>"#,
            r#"<qti-set-outcome-value identifier="SCORE">
                 <qti-map-response-point identifier="RESPONSE"/>
               </qti-set-outcome-value>"#,
        ))
        .await;
        attempt.item().await;
        let answer = json!({ "RESPONSE": { "base": { "point": point } } });
        let saved = attempt.save_responses("I1", "save-1", 0, &answer).await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        attempt.submit("I1", 1).await;
        attempt.end().await;
        let result = attempt
            .tenant
            .client
            .get(&format!("/v1/attempts/{}/result", attempt.id))
            .await
            .json();
        assert_eq!(
            result["items"][0]["outcomes"],
            json!({ "SCORE": { "base": { "float": score } } }),
            "{point:?}"
        );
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
            .upload(&root, "images/planet", "application/octet-stream", &image, None)
            .await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
        let item = processed_item_of(
            "centre",
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point">
                 <qti-area-mapping default-value="0">
                   <qti-area-map-entry shape="circle" coords="50%,50%,10%" mapped-value="1"/>
                 </qti-area-mapping>
               </qti-response-declaration>
               <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#,
            r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
                 <img src="../images/planet" alt="A rust-coloured planet"/>
               </qti-select-point-interaction>"#,
            r#"<qti-set-outcome-value identifier="SCORE">
                 <qti-map-response-point identifier="RESPONSE"/>
               </qti-set-outcome-value>"#,
        );
        let created = client
            .post_document("/v1/items", &root, "items/centre.xml", &item, None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let test = client
            .post_document(
                "/v1/tests",
                &root,
                "test.xml",
                &test("centre", &item_ref("I1", "items/centre.xml")),
                None,
            )
            .await;
        assert_eq!(test.status, StatusCode::CREATED, "{}", test.text());
        test.json()["id"]
            .as_str()
            .expect("the test has an identifier")
            .to_owned()
    })
    .await;
    attempt.item().await;
    let answer = json!({ "RESPONSE": { "base": { "point": [90, 90] } } });
    let saved = attempt.save_responses("I1", "save-1", 0, &answer).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    attempt.submit("I1", 1).await;
    attempt.end().await;
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        result["items"][0]["outcomes"],
        json!({ "SCORE": { "base": { "float": 1.0 } } })
    );
}

/// kernel/deliveries#Vendor-defined interaction
#[tokio::test]
async fn a_test_whose_items_use_custom_interactions_is_refused_naming_each_use() {
    let (tenant, test) = imported(&package_of_items(&[
        item("q1", "Red planet", None),
        custom_interaction_item("q2"),
        custom_interaction_item("q7"),
    ]))
    .await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("content_not_deliverable")
        )
    );
    assert_eq!(
        response.json()["errors"],
        json!([
            {
                "file": "items/item-2.xml",
                "line": 6,
                "column": 5,
                "detail": "the item q2 uses qti-custom-interaction, whose behaviour QTI leaves to a vendor"
            },
            {
                "file": "items/item-3.xml",
                "line": 6,
                "column": 5,
                "detail": "the item q7 uses qti-custom-interaction, whose behaviour QTI leaves to a vendor"
            }
        ])
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/deliveries#Vendor-defined operator
#[tokio::test]
async fn a_test_whose_item_scores_by_a_custom_operator_is_refused_naming_the_use() {
    let (tenant, test) = imported(&package_of_items(&[
        item("q1", "Red planet", None),
        custom_operator_item("q4"),
    ]))
    .await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("content_not_deliverable")
        )
    );
    assert_eq!(
        response.json()["errors"],
        json!([{
            "file": "items/item-2.xml",
            "line": 12,
            "column": 7,
            "detail": "the item q4 uses qti-custom-operator, whose behaviour QTI leaves to a vendor"
        }])
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

#[tokio::test]
async fn a_test_whose_section_document_uses_a_custom_operator_is_refused_naming_the_document() {
    let members = r#"<qti-pre-condition><qti-custom-operator class="org.example.Orbit"/></qti-pre-condition>
  <qti-assessment-item-ref identifier="q2" href="../items/q2.xml"/>"#;
    let references = format!(
        "{}{}",
        item_ref("q1", "items/q1.xml"),
        section_ref("M", "sections/moons.xml")
    );
    let (tenant, test) = imported(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &references),
        ),
        (
            SECTION_TYPE,
            "sections/moons.xml".to_owned(),
            section("M", "Moons", members),
        ),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", None),
        ),
        (
            ITEM_TYPE,
            "items/q2.xml".to_owned(),
            item("q2", "Moons", None),
        ),
    ]))
    .await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("content_not_deliverable")
        )
    );
    assert_eq!(
        response.json()["errors"],
        json!([{
            "file": "sections/moons.xml",
            "line": 2,
            "column": 22,
            "detail": "the section M uses qti-custom-operator, whose behaviour QTI leaves to a vendor"
        }])
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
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
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.json());
}

#[tokio::test]
async fn a_test_whose_two_references_share_one_item_file_is_delivered() {
    let (tenant, test) = imported(&provatia_service_testing::content::edited(
        "test.xml",
        r#"identifier="I2" href="items/item-2.xml""#,
        r#"identifier="I2" href="items/item-1.xml""#,
    ))
    .await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
}
