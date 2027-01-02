//! The descriptions of content versions: their outcomes, interactions,
//! adaptive sections, and vendor-defined extensions, which a tool reads
//! without parsing QTI.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    MATERIALS, item, item_of, item_ref, keyed_item, section, section_ref, stimulus, test,
};
use crate::support::{Tenant, TenantClient};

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

/// The description of version 1 of the content object `id`.
async fn description_of(client: &TenantClient, id: &str) -> Value {
    let response = client
        .get(&format!("/v1/content/{id}/versions/1/description"))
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
        .get(&format!("/v1/content/{test}/versions/1/description"))
        .await;
    assert_eq!(description.status, StatusCode::OK);
    assert_eq!(
        description.json(),
        json!({
            "answer_scores": [],
            "kind": "test",
            "qti_identifier": "planets",
            "title": "Planets",
            "root": import["root"],
            "path": "test.xml",
            "outcomes": [{ "identifier": "SCORE", "cardinality": "single", "base_type": "float", "maximum": 3.0 }],
            "interactions": ["qti-choice-interaction"],
            "context_variables": [],
            "plays_sound": false,
            "adaptive_sections": [],
            "vendor_extensions": [],
            "unmatched_keys": [],
            "companion_materials": [],
            "items": [
                { "qti_identifier": "largest-planet", "title": "Largest planet" },
                { "qti_identifier": "morning-star", "title": "Morning star" },
                { "qti_identifier": "red-planet", "title": "Red planet" },
            ],
            "structure": {
                "time_limits": {},
                "shows_solutions": false,
                "parts": [{
                    "identifier": "P1",
                    "navigation_mode": "nonlinear",
                    "submission_mode": "individual",
                    "time_limits": {},
                    "sections": [{
                        "depth": 0,
                        "identifier": "S1",
                        "title": "Planets",
                        "visible": true,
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
        .get(&format!("/v1/content/{item}/versions/1/description"))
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
    let q1 = item("q1", "Red planet", None)
        .replace(
            r#"time-dependent="false""#,
            r#"time-dependent="false" data-questions="10""#,
        )
        .replace(
            "</qti-correct-response>",
            r#"</qti-correct-response><qti-mapping default-value="-1"><qti-map-entry map-key="ChoiceB" mapped-value="4"/></qti-mapping>"#,
        )
        .replace("match_correct", "map_response");
    let page = q1.replace("\"10\"", "\"0\"").replace("q1", "page");
    for (path, item) in [("items/q1.xml", &q1), ("items/page.xml", &page)] {
        let created = client.create_content(&root, path, item, None).await;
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
            r#"  <qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier"/>
  <qti-time-limits min-time="60" max-time="5400"/>
  <qti-test-part"#,
        )
        .replace(
            "    <qti-assessment-section",
            r#"    <qti-pre-condition><qti-member><qti-base-value base-type="identifier">P1</qti-base-value><qti-variable identifier="SUBJECTS"/></qti-member></qti-pre-condition>
    <qti-item-session-control show-solution="true"/>
    <qti-assessment-section"#,
        )
        .replace(
            r#" identifier="P1""#,
            r#" identifier="P1" title="Astronomy""#,
        );
    let created = client.create_content(&root, "test.xml", &timed, None).await;

    let description = description_of(client, &created.created_id()).await;

    assert_eq!(
        description["questions"],
        json!({ "I1": 10, "I2": 10, "I3": 0 })
    );
    let part = &description["structure"]["parts"][0];
    let section = &part["sections"][0];
    assert_eq!(
        (
            &description["structure"]["time_limits"],
            &description["structure"]["shows_solutions"],
            &part["title"],
            (&part["chosen_by"], &part["presented_unchosen"]),
            &section["time_limits"],
            (
                &section["presented"],
                &section["visible"],
                &section["penalty"]
            )
        ),
        (
            &json!({ "minimum_seconds": 60.0, "maximum_seconds": 5400.0 }),
            &json!(true),
            &json!("Astronomy"),
            (&json!("SUBJECTS"), &json!(false)),
            &json!({ "minimum_seconds": 20.0, "maximum_seconds": 600.0 }),
            (
                &json!(1),
                &json!(true),
                &json!({ "wrong_answer": "points", "no_answer": "nothing" })
            )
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
        .get(&format!("/v1/content/{test}/versions/1/description"))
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
        .create_content(&root, "items/essay.xml", &essay, None)
        .await;

    let description = description_of(client, &created.created_id()).await;

    assert_eq!(
        description["outcomes"][0],
        json!({ "identifier": "SCORE", "cardinality": "single", "base_type": "float", "minimum": 1.0, "maximum": 5.0, "external_scored": "human", "view": ["candidate", "scorer"], "interpretation": "Points for the essay" })
    );
}

/// kernel/content-repository#Client reads a test's context variables
#[tokio::test]
async fn a_test_versions_description_gives_its_sections_and_the_interactions_of_its_items() {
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
        ("items/q1.xml", item("q1", "Red planet", None)),
        ("items/q2.xml", subjects),
        ("sections/further.xml", further),
        ("test.xml", planets),
    ];
    let created = client.create_each(&root, documents).await;
    let adaptive_sections =
        json!([{ "identifier": "further", "engine": "https://cat.example.org/engine" }]);

    let description = description_of(client, &created[3]).await;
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
    let description = description_of(client, &created[2]).await;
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

/// kernel/content-repository#Client reads the items a test version pins
/// kernel/content-repository#Client reads which items of a test need a score from outside
#[tokio::test]
async fn a_test_versions_description_lists_the_items_it_pins_and_what_each_awaits() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let marked = text_entry_item("q2").replace(
        "  <qti-item-body>",
        r#"  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="5" external-scored="human"/>
  <qti-outcome-declaration identifier="MOONS" cardinality="single" base-type="integer"/>
  <qti-item-body>"#,
    );
    let further = section("further", "Moons", &item_ref("I2", "../items/q2.xml"));
    let references =
        item_ref("I1", "items/q1.xml") + &section_ref("further", "sections/further.xml");
    let documents = [
        ("items/q1.xml", item("q1", "Red planet", None)),
        ("items/q2.xml", marked),
        ("sections/further.xml", further),
        ("test.xml", test("planets", &references)),
    ];
    let created = client.create_each(&root, documents).await;

    let description = description_of(client, &created[3]).await;

    // Each is named by its own identifier, and not by its reference's.
    assert_eq!(
        description["items"],
        json!([
            { "qti_identifier": "q1", "title": "Red planet" },
            {
                "qti_identifier": "q2",
                "title": "Moons",
                "externally_scored": [{
                    "identifier": "SCORE", "cardinality": "single", "base_type": "float",
                    "maximum": 5.0, "external_scored": "human"
                }]
            },
        ])
    );
}

/// kernel/content-repository#Recording in a shared stimulus
#[tokio::test]
async fn a_test_plays_the_sounds_of_the_stimuli_it_pins() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let stimulus = |identifier: &str, body: &str| {
        format!(
            r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="Station"><qti-stimulus-body>{body}</qti-stimulus-body></qti-assessment-stimulus>"#
        )
    };
    let presenting = |identifier: &str, stimulus: &str| {
        text_entry_item(identifier).replace(
            "  <qti-item-body",
            &format!(
                r#"  <qti-assessment-stimulus-ref identifier="S" href="../stimuli/{stimulus}.xml"/>
  <qti-item-body"#
            ),
        )
    };
    let documents = [
        (
            "stimuli/heard.xml",
            stimulus("heard", r#"<audio src="heard.mp3"/>"#),
        ),
        ("stimuli/read.xml", stimulus("read", "<p>Platform 2</p>")),
        ("items/q1.xml", presenting("q1", "heard")),
        ("items/q2.xml", presenting("q2", "read")),
        ("heard.xml", test("heard", &item_ref("I1", "items/q1.xml"))),
        ("read.xml", test("read", &item_ref("I1", "items/q2.xml"))),
    ];
    let uploaded = client
        .upload(&root, "stimuli/heard.mp3", "audio/mpeg", b"heard", None)
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    let created = client.create_each(&root, documents).await;
    let mut plays = Vec::new();
    for id in &created {
        plays.push(description_of(client, id).await["plays_sound"].clone());
    }
    assert_eq!(plays, [true, false, false, false, true, false]);
}

#[tokio::test]
async fn a_description_lists_the_vendor_extensions_of_its_document() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let orbit = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbit" title="Orbit" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-response-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-custom-operator class="org.example.Orbit">
        <qti-variable identifier="RESPONSE"/>
      </qti-custom-operator>
    </qti-set-outcome-value>
  </qti-response-processing>
</qti-assessment-item>
"#;
    let response = client
        .create_content(&root, "items/orbit.xml", orbit, None)
        .await;
    let description = description_of(client, &response.created_id()).await;
    assert_eq!(
        description["vendor_extensions"],
        json!([{
            "kind": "qti-custom-operator", "path": "items/orbit.xml", "title": "Orbit",
            "line": 6, "column": 7,
        }])
    );

    let response = client
        .create_content(
            &root,
            "stimuli/passage.xml",
            &stimulus("passage", "The red planet"),
            None,
        )
        .await;
    let description = description_of(client, &response.created_id()).await;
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

/// kernel/content-repository#Extension in an item of a test
#[tokio::test]
async fn a_description_names_the_first_vendor_extension_of_each_document_it_leads_to() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let of_each = |markup: fn(&str) -> String| ["MARS", "MOON"].map(markup).concat();
    let map = item_of(
        "map",
        &of_each(|identifier| {
            format!(
                r#"<qti-response-declaration identifier="{identifier}" cardinality="single" base-type="string"/>"#
            )
        }),
        &of_each(|identifier| {
            format!(r#"<qti-custom-interaction response-identifier="{identifier}"/>"#)
        }),
    )
    .replace(r#"title="Planets""#, r#"title="Map""#);
    let moons = format!(
        r#"<qti-pre-condition><qti-custom-operator class="org.example.Orbit"/></qti-pre-condition>{}"#,
        item_ref("I2", "../items/q2.xml")
    );
    let members = [
        r#"<qti-selection select="1" xmlns:v="urn:example:vendor" v:strategy="balanced"/>"#,
        &item_ref("I1", "items/q1.xml"),
        &section_ref("M", "sections/moons.xml"),
    ]
    .concat();
    let created = client
        .create_each(
            &root,
            [
                ("items/q1.xml", item("q1", "Red planet", None)),
                ("items/q2.xml", map),
                ("sections/moons.xml", section("M", "Moons", &moons)),
                ("test.xml", test("planets", &members)),
            ],
        )
        .await;
    let [in_test, in_map, in_moons] = [
        ("qti-selection", "test.xml", "Planets", 4, 7),
        ("qti-custom-interaction", "items/q2.xml", "Map", 3, 18),
        ("qti-custom-operator", "sections/moons.xml", "Moons", 2, 22),
    ]
    .map(|(kind, path, title, line, column)| {
        json!({ "kind": kind, "path": path, "title": title, "line": line, "column": column })
    });

    let of_test = description_of(client, &created[3]).await;
    assert_eq!(
        of_test["vendor_extensions"],
        json!([in_test, in_map, in_moons])
    );
    let of_section = description_of(client, &created[2]).await;
    assert_eq!(of_section["vendor_extensions"], json!([in_moons, in_map]));
}

#[tokio::test]
async fn a_description_names_the_entries_of_a_table_that_no_number_reaches() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let materials = "<qti-companion-materials-info>";
    let grades = r#"<qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="identifier"><qti-interpolation-table><qti-interpolation-table-entry source-value="0" target-value="E"/><qti-interpolation-table-entry source-value="50" target-value="C"/><qti-interpolation-table-entry source-value="80" target-value="A"/></qti-interpolation-table></qti-outcome-declaration>"#;
    let item = keyed_item("phobos", "A", "").replace(materials, &[grades, materials].concat());
    let created = client
        .create_content(&root, "items/phobos.xml", &item, None)
        .await
        .created_id();
    assert_eq!(
        description_of(client, &created).await["outcomes"],
        json!([
            { "identifier": "SCORE", "cardinality": "single", "base_type": "float" },
            { "identifier": "GRADE", "cardinality": "single", "base_type": "identifier", "unreached_entries": ["50", "80"] },
        ])
    );
}

/// kernel/content-repository#Client reads a key that names no option
/// kernel/content-repository#Client reads a wrong key on which some score
/// kernel/content-repository#Client reads a key of more options than may be chosen
/// kernel/content-repository#Client reads a question's companion materials
#[tokio::test]
async fn an_items_description_says_what_will_not_work_in_it() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    for path in ["items/periods.pdf", "items/map.pdf"] {
        let uploaded = client
            .upload(&root, path, "application/pdf", b"%PDF-1.7", None)
            .await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    }
    let created = client
        .create_content(
            &root,
            "items/phobos.xml",
            &keyed_item("phobos", "C", MATERIALS),
            None,
        )
        .await
        .created_id();
    let description = description_of(client, &created).await;
    assert_eq!(description["key_fault"], "scores_nobody");
    assert_eq!(
        description["unmatched_keys"],
        json!([{
            "variable": "RESPONSE",
            "values": ["C"],
            "options": ["A", "B"],
            "line": 2,
            "column": 3,
        }])
    );
    assert_eq!(
        description["companion_materials"],
        json!([
            { "kind": "calculator", "title": "A scientific calculator" },
            { "kind": "digital_material", "title": "Orbital periods" },
            { "kind": "digital_material" },
        ])
    );

    let sound = client
        .create_content(
            &root,
            "items/deimos.xml",
            &keyed_item("deimos", "A", ""),
            None,
        )
        .await
        .created_id();
    let description = description_of(client, &sound).await;
    assert_eq!(description.get("key_fault"), None);
    assert_eq!(description["unmatched_keys"], json!([]));
    assert_eq!(description.get("hidden_entries"), None);
    assert_eq!(description["companion_materials"], json!([]));

    let correct = "<qti-correct-response><qti-value>A</qti-value></qti-correct-response>";
    let mapping = r#"<qti-mapping><qti-map-entry map-key="A" mapped-value="1"/><qti-map-entry map-key="E" mapped-value="1"/></qti-mapping>"#;
    let mapped = keyed_item("mimas", "A", "")
        .replace(correct, mapping)
        .replace("match_correct", "map_response");
    let mapped = client
        .create_content(&root, "items/mimas.xml", &mapped, None)
        .await
        .created_id();
    let description = description_of(client, &mapped).await;
    assert_eq!(description["key_fault"], "unmatched_key");
    assert_eq!(description["unmatched_keys"][0]["values"], json!(["E"]));

    let all = keyed_item(
        "rhea",
        "A</qti-value><qti-value>B</qti-value><qti-value>C",
        "",
    )
    .replace(
        r#"cardinality="single" base-type="identifier""#,
        r#"cardinality="multiple" base-type="identifier""#,
    )
    .replace(r#"max-choices="1""#, r#"max-choices="2""#)
    .replace(
        "</qti-choice-interaction>",
        r#"<qti-simple-choice identifier="C">Rhea</qti-simple-choice></qti-choice-interaction>"#,
    );
    let all = client
        .create_content(&root, "items/rhea.xml", &all, None)
        .await
        .created_id();
    let description = description_of(client, &all).await;
    assert_eq!(description["key_fault"], "scores_nobody");
    assert_eq!(
        description["unmatched_keys"],
        json!([{
            "variable": "RESPONSE",
            "values": [],
            "most": 2,
            "options": ["A", "B", "C"],
            "line": 2,
            "column": 3,
        }])
    );
}

/// kernel/content-repository#Client reads an entry that no answer reaches
#[tokio::test]
async fn an_items_description_gives_the_entries_of_a_mapping_that_no_answer_reaches() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let correct = "<qti-correct-response><qti-value>A</qti-value></qti-correct-response>";
    let typed = r#"<qti-mapping><qti-map-entry map-key="Mimas" mapped-value="0.5"/><qti-map-entry map-key="Mimas" mapped-value="1" case-sensitive="true"/></qti-mapping>"#;
    let typed = keyed_item("dione", "A", "")
        .replace(correct, typed)
        .replace(r#"base-type="identifier""#, r#"base-type="string""#)
        .replace("match_correct", "map_response");
    let body = typed.find("<qti-choice-interaction").expect("a choice");
    let end = "</qti-choice-interaction>";
    let after = typed.find(end).expect("its end") + end.len();
    let typed = format!(
        r#"{}<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>{}"#,
        &typed[..body],
        &typed[after..]
    );
    let typed = client
        .create_content(&root, "items/dione.xml", &typed, None)
        .await
        .created_id();
    let description = description_of(client, &typed).await;
    assert_eq!(
        description["hidden_entries"],
        json!([{ "variable": "RESPONSE", "keys": ["Mimas"] }])
    );
}
