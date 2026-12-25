//! The descriptions of content versions: their outcomes, interactions,
//! adaptive sections, conformance features, and vendor-defined extensions,
//! which a tool reads without parsing QTI.

use provatia_qti::{AssessmentItem, AssessmentTest, Feature};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::Tenant;
use crate::support::documents::{item, item_ref, section, section_ref, stimulus, test};

/// The feature identifiers `features` lists, as the API writes them.
fn tokens(features: impl IntoIterator<Item = Feature>) -> Value {
    features.into_iter().map(Feature::token).collect()
}

/// A text entry item with the QTI identifier `identifier`.
fn text_entry_item(identifier: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="Moons" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
  <qti-item-body><p>Mars has <qti-text-entry-interaction response-identifier="RESPONSE"/> moons.</p></qti-item-body>
</qti-assessment-item>
"#
    )
}

/// The description of version 1 of the content object of the
/// representation `object`, at `collection`.
async fn description_of(tenant: &Tenant, collection: &str, object: &Value) -> Value {
    let id = object["id"]
        .as_str()
        .expect("a content object has an identifier");
    let response = tenant
        .client
        .get(&format!("{collection}/{id}/versions/1/description"))
        .await;
    assert_eq!(response.status, StatusCode::OK);
    response.json()
}

/// kernel/content-repository#Location of a version
/// kernel/content-repository#Client reads a test's structure
#[tokio::test]
async fn the_planets_tests_description_lists_its_outcomes_with_their_ranges() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let import = client
        .import(&provatia_service_testing::content::files())
        .await
        .json();
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    let description = client
        .get(&format!("/v1/tests/{test}/versions/1/description"))
        .await;
    assert_eq!(description.status, StatusCode::OK);
    let planets_test = String::from_utf8(provatia_service_testing::content::file("test.xml"))
        .expect("the planets test is UTF-8");
    let features = AssessmentTest::read(&planets_test)
        .expect("the planets test reads")
        .conformance_features();
    assert_eq!(
        description.json(),
        json!({
            "kind": "test",
            "qti_identifier": "planets",
            "title": "Planets",
            "root": import["root"],
            "path": "test.xml",
            "outcomes": [{ "identifier": "SCORE", "cardinality": "single", "base_type": "float", "maximum": 3.0 }],
            "interactions": ["qti-choice-interaction"],
            "context_variables": [],
            "adaptive_sections": [],
            "features": tokens(features),
            "vendor_extensions": [], "misfit_rules": [],
            "items": ["largest-planet", "morning-star", "red-planet"],
            "structure": {
                "time_limits": {},
                "parts": [{
                    "identifier": "P1",
                    "navigation_mode": "nonlinear",
                    "submission_mode": "individual",
                    "time_limits": {},
                    "sections": [{
                        "depth": 0,
                        "identifier": "S1",
                        "title": "Planets",
                        "time_limits": {},
                        "item_references": ["I1", "I2", "I3"]
                    }]
                }]
            }
        })
    );

    let item = import["items"][0]["id"]
        .as_str()
        .expect("the import holds an item");
    let description = client
        .get(&format!("/v1/items/{item}/versions/1/description"))
        .await
        .json();
    assert_eq!(description["kind"], "item");
    assert_eq!(
        (&description["root"], &description["path"]),
        (&import["root"], &import["items"][0]["path"])
    );
    assert_eq!(
        description["interactions"],
        json!(["qti-choice-interaction"])
    );
    assert_eq!(description["outcomes"][0]["identifier"], "SCORE");
}

/// kernel/content-repository#Client reads a test's structure
/// kernel/content-repository#Client reads which items stand for several questions
#[tokio::test]
async fn a_tests_structure_gives_its_time_limits_titles_and_how_many_items_are_presented() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = item("q1", "Red planet", None).replace(
        r#"time-dependent="false""#,
        r#"time-dependent="false" data-questions="10""#,
    );
    let page = q1.replace("\"10\"", "\"0\"").replace("q1", "page");
    for (path, item) in [("items/q1.xml", &q1), ("items/page.xml", &page)] {
        let created = client
            .post_document("/v1/items", &root, path, item, None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    }
    let references = format!(
        r#"<qti-time-limits min-time="20" max-time="600"/><qti-selection select="1"/>{}{}{}"#,
        item_ref("I1", "items/q1.xml"),
        item_ref("I2", "items/q1.xml"),
        item_ref("I3", "items/page.xml")
    );
    let timed = test("planets", &references)
        .replace(
            "  <qti-test-part",
            r#"  <qti-time-limits min-time="60" max-time="5400"/>
  <qti-test-part"#,
        )
        .replace(
            r#" identifier="P1""#,
            r#" identifier="P1" title="Astronomy""#,
        );
    let created = client
        .post_document("/v1/tests", &root, "test.xml", &timed, None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());

    let description = description_of(&tenant, "/v1/tests", &created.json()).await;

    assert_eq!(
        description["questions"],
        json!({ "I1": 10, "I2": 10, "I3": 0 })
    );
    let part = &description["structure"]["parts"][0];
    let section = &part["sections"][0];
    assert_eq!(
        (
            &description["structure"]["time_limits"],
            &part["title"],
            &section["time_limits"],
            &section["presented"]
        ),
        (
            &json!({ "minimum_seconds": 60.0, "maximum_seconds": 5400.0 }),
            &json!("Astronomy"),
            &json!({ "minimum_seconds": 20.0, "maximum_seconds": 600.0 }),
            &json!(1)
        ),
        "{description}"
    );
}

/// kernel/content-repository#Client reads a test's score range
#[tokio::test]
async fn a_tool_reads_a_tests_score_range_from_its_description() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let files = provatia_service_testing::content::edited(
        "test.xml",
        r#"normal-maximum="3""#,
        r#"normal-maximum="40""#,
    );
    let import = client.import(&files).await.json();
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    let description = client
        .get(&format!("/v1/tests/{test}/versions/1/description"))
        .await
        .json();
    let score = &description["outcomes"][0];
    assert_eq!(
        (&score["identifier"], &score["maximum"]),
        (&json!("SCORE"), &json!(40.0))
    );
}

#[tokio::test]
async fn an_outcome_scored_by_a_person_is_described_as_scored_externally() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let essay = item("essay", "Essay", None).replace(
        r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#,
        r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="1" normal-maximum="5" view="candidate scorer" interpretation="Points for the essay"/>"#,
    );
    let created = client
        .post_document("/v1/items", &root, "items/essay.xml", &essay, None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());

    let description = description_of(&tenant, "/v1/items", &created.json()).await;

    assert_eq!(
        description["outcomes"][0],
        json!({ "identifier": "SCORE", "cardinality": "single", "base_type": "float", "minimum": 1.0, "maximum": 5.0, "external_scored": "human", "view": ["candidate", "scorer"], "interpretation": "Points for the essay" })
    );
}

/// kernel/content-repository#Client reads a test's context variables
/// kernel/content-repository#Client reads the items a test version pins
#[tokio::test]
async fn a_test_versions_description_lists_the_items_it_pins_and_their_interactions() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let adaptive = r#"<qti-adaptive-selection><qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/></qti-adaptive-selection>"#;
    let further = section(
        "further",
        "Further planets",
        &format!("{adaptive}{}", item_ref("I2", "../items/q2.xml")),
    );
    // An adaptive section is a member of its test part (CAT 1.0
    // implementation guide, section 2.3).
    let planets = test("planets", &item_ref("I1", "items/q1.xml"))
        .replace(
            "  </qti-test-part>",
            &format!(
                "    {}\n  </qti-test-part>",
                section_ref("further", "sections/further.xml")
            ),
        )
        .replace(
            "  <qti-test-part",
            r#"  <qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>
  <qti-test-part"#,
        );
    let subjects = text_entry_item("q2").replace(
        "  <qti-response-declaration",
        r#"  <qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier"/>
  <qti-response-declaration"#,
    );
    let documents = [
        ("/v1/items", "items/q1.xml", item("q1", "Red planet", None)),
        ("/v1/items", "items/q2.xml", subjects),
        ("/v1/sections", "sections/further.xml", further),
        ("/v1/tests", "test.xml", planets),
    ];
    let mut created = Vec::new();
    for (collection, path, document) in documents {
        let response = client
            .post_document(collection, &root, path, &document, None)
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
        created.push(response.json());
    }
    let adaptive_sections =
        json!([{ "identifier": "further", "engine": "https://cat.example.org/engine" }]);

    let description = description_of(&tenant, "/v1/tests", &created[3]).await;
    assert_eq!(
        (
            &description["kind"],
            &description["interactions"],
            &description["adaptive_sections"]
        ),
        (
            &json!("test"),
            &json!(["qti-choice-interaction", "qti-text-entry-interaction"]),
            &adaptive_sections
        )
    );
    let sections: Vec<(&Value, &Value, &Value)> = description["structure"]["parts"][0]["sections"]
        .as_array()
        .expect("the sections of the test part")
        .iter()
        .map(|section| {
            (
                &section["depth"],
                &section["identifier"],
                &section["item_references"],
            )
        })
        .collect();
    assert_eq!(
        sections,
        [
            (&json!(0), &json!("S1"), &json!(["I1"])),
            (&json!(0), &json!("further"), &json!(["I2"]))
        ],
        "the section document the version pins is described in its place"
    );
    assert_eq!(
        description["context_variables"],
        json!([
            { "identifier": "COHORT", "cardinality": "single", "base_type": "string" },
            { "identifier": "SUBJECTS", "cardinality": "multiple", "base_type": "identifier" },
        ])
    );
    // Each item is named by its own identifier, and not by its reference's.
    assert_eq!(description["items"], json!(["q1", "q2"]));
    let description = description_of(&tenant, "/v1/sections", &created[2]).await;
    assert_eq!(
        (
            &description["kind"],
            &description["interactions"],
            &description["adaptive_sections"]
        ),
        (
            &json!("section"),
            &json!(["qti-text-entry-interaction"]),
            &adaptive_sections
        )
    );
}

#[tokio::test]
async fn a_description_lists_the_features_extensions_and_misfit_rules_of_its_document() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let orbit = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbit" title="Orbit" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-outcome-declaration identifier="TURNS" cardinality="single" base-type="float"/>
  <qti-response-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-custom-operator class="org.example.Orbit">
        <qti-variable identifier="RESPONSE"/>
      </qti-custom-operator>
    </qti-set-outcome-value>
    <qti-set-outcome-value identifier="TURNS"><qti-round><qti-variable identifier="RESPONSE"/></qti-round></qti-set-outcome-value>
  </qti-response-processing>
</qti-assessment-item>
"#;
    let response = client
        .post_document("/v1/items", &root, "items/orbit.xml", orbit, None)
        .await;
    let description = description_of(&tenant, "/v1/items", &response.json()).await;
    let features = AssessmentItem::read(orbit)
        .expect("the item reads")
        .conformance_features();
    assert_eq!(description["features"], tokens(features));
    assert_eq!(
        description["vendor_extensions"],
        json!([{ "kind": "qti-custom-operator", "line": 6, "column": 7 }])
    );

    assert_eq!(
        description["misfit_rules"],
        json!([{
            "variable": "TURNS",
            "declared": "single float",
            "given": "single integer",
            "line": 10,
            "column": 5,
        }])
    );

    let response = client
        .post_document(
            "/v1/stimuli",
            &root,
            "stimuli/passage.xml",
            &stimulus("passage", "The red planet"),
            None,
        )
        .await;
    let description = description_of(&tenant, "/v1/stimuli", &response.json()).await;
    assert_eq!(
        (
            &description["kind"],
            &description["title"],
            &description["outcomes"],
            &description["interactions"]
        ),
        (
            &json!("stimulus"),
            &json!("The red planet"),
            &json!([]),
            &json!([])
        )
    );
}
