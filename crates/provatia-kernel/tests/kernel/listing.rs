//! Listing a tenant's content objects of every kind, filtered by kind, QTI
//! identifier, and title.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::Tenant;
use crate::support::documents::{
    ESSAY, ITEM_TYPE, essays, item, item_of, item_ref, package, section, stimulus, test,
};

/// The kind and the QTI identifier of each content object `/v1/content`
/// lists with the query `query`, in the list's order.
async fn listed(tenant: &Tenant, query: &str) -> Vec<Value> {
    let response = tenant.client.get(&format!("/v1/content?{query}")).await;
    assert_eq!(response.status, StatusCode::OK, "{query}");
    response.json()["data"]
        .as_array()
        .expect("a page has data")
        .iter()
        .map(|object| json!([object["kind"], object["qti_identifier"]]))
        .collect()
}

/// kernel/content-repository#Listing filtered by kind
#[tokio::test]
async fn content_is_listed_by_kind_qti_identifier_and_title() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let documents = [
        ("items/q1.xml", item("q1", "Red planet", None)),
        ("items/q2.xml", item("q2", "Moons of Mars", None)),
        (
            "sections/planets.xml",
            section("planets", "Planets", &item_ref("I1", "../items/q1.xml")),
        ),
        ("stimuli/passage.xml", stimulus("passage", "The red planet")),
        ("test.xml", test("planets", &item_ref("I1", "items/q1.xml"))),
    ];
    client.create_each(&root, documents).await;

    assert_eq!(
        listed(&tenant, "kind=test").await,
        [json!(["test", "planets"])]
    );
    assert_eq!(
        listed(&tenant, "kind=item").await,
        [json!(["item", "q1"]), json!(["item", "q2"])]
    );
    assert_eq!(
        listed(&tenant, "qti_identifier=planets").await,
        [json!(["section", "planets"]), json!(["test", "planets"])]
    );
    assert_eq!(
        listed(&tenant, "title=red%20PLANET").await,
        [json!(["item", "q1"]), json!(["stimulus", "passage"])]
    );
    assert_eq!(
        listed(&tenant, "kind=item&title=mars&limit=1").await,
        [json!(["item", "q2"])]
    );
    assert_eq!(
        listed(&tenant, "qti_identifier=q2&title=o").await,
        [json!(["item", "q2"])]
    );
}

/// kernel/content-repository#Title whose accents are characters of their own
/// kernel/content-repository#Title in another case than its letters
#[tokio::test]
async fn a_title_is_found_in_any_case_and_by_either_encoding_of_its_accents() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    for (identifier, title) in [
        ("q1", "Ge\u{301}ome\u{301}trie"),
        ("q2", "g\u{e9}om\u{c9}trie"),
    ] {
        let document = item(identifier, title, None);
        let path = format!("items/{identifier}.xml");
        client
            .create_content(&root, &path, &document, None)
            .await
            .created_id();
    }
    // As in a database whose locale knows the case of ASCII alone.
    sqlx::query(r#"ALTER TABLE content_objects ALTER COLUMN title TYPE text COLLATE "C""#)
        .execute(&tenant.database())
        .await
        .expect("the column's collation changes");
    for typed in ["title=G%C3%89OM%C3%A9", "title=ge%CC%81ome%CC%81"] {
        assert_eq!(
            listed(&tenant, typed).await,
            [json!(["item", "q1"]), json!(["item", "q2"])],
            "{typed}"
        );
    }
}

/// The characters that stand for others in a pattern stand for themselves
/// in a title searched for, and a title an object no longer has finds
/// nothing.
#[tokio::test]
async fn a_title_is_found_by_its_characters_as_they_are_in_its_latest_version() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    for (identifier, title) in [
        ("q1", "50% of Mars"),
        ("q2", r"Mars_red\planet"),
        ("q3", "Mars"),
    ] {
        let path = format!("items/{identifier}.xml");
        let created = client
            .create_content(&root, &path, &item(identifier, title, None), None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    }

    assert_eq!(listed(&tenant, "title=%25").await, [json!(["item", "q1"])]);
    assert_eq!(listed(&tenant, "title=s_r").await, [json!(["item", "q2"])]);
    assert_eq!(
        listed(&tenant, "title=d%5CP").await,
        [json!(["item", "q2"])]
    );
    let objects = client.get("/v1/content?qti_identifier=q3").await.json();
    let id = objects["data"][0]["id"]
        .as_str()
        .expect("an item has an identifier")
        .to_owned();
    let revised = client
        .create_version(&id, &root, "items/q3.xml", &item("q3", "Venus", None), None)
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    assert_eq!(
        listed(&tenant, "title=mars").await,
        [json!(["item", "q1"]), json!(["item", "q2"])]
    );
    assert_eq!(
        listed(&tenant, "title=venus").await,
        [json!(["item", "q3"])]
    );
}

#[tokio::test]
async fn an_unknown_kind_or_an_invalid_qti_identifier_is_refused_naming_each() {
    let tenant = Tenant::new(&["content:read"]).await;
    let response = tenant
        .client
        .get("/v1/content?kind=quiz&qti_identifier=two%20words&limit=0")
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let fields: Vec<Value> = response.json()["errors"]
        .as_array()
        .expect("the problem lists the fields")
        .iter()
        .map(|error| error["field"].clone())
        .collect();
    assert_eq!(
        fields,
        [json!("limit"), json!("kind"), json!("qti_identifier")]
    );
}

/// kernel/content-repository#Object of two versions
#[tokio::test]
async fn a_content_object_is_listed_with_its_latest_version() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let created = client
        .create_content(&root, "items/q1.xml", &item("q1", "Red planet", None), None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let listed_first = client.get("/v1/content").await.json();
    let id = created.json()["id"]
        .as_str()
        .expect("an item has an identifier")
        .to_owned();
    let revised = client
        .create_version(
            &id,
            &root,
            "items/q1.xml",
            &item("q1", "The red planet", None),
            None,
        )
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());

    let listed = client.get("/v1/content").await.json();

    assert_eq!(listed_first["data"][0]["version"], 1);
    assert_eq!(
        (&listed["data"][0]["title"], &listed["data"][0]["version"]),
        (&json!("The red planet"), &json!(2))
    );
}

/// The declaration of the response `RESPONSE`, a string.
const TEXT_RESPONSE: &str =
    r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>"#;

/// The item `identifier` whose body holds a media interaction and an
/// extended text interaction.
fn listening(identifier: &str) -> String {
    let declarations = format!(
        r#"<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>{TEXT_RESPONSE}"#
    );
    let body = r#"<qti-media-interaction response-identifier="PLAYS" autostart="false"><object data="mars.mp3" type="audio/mpeg"/></qti-media-interaction>
      <qti-extended-text-interaction response-identifier="RESPONSE"/>"#;
    item_of(identifier, &declarations, body)
}

/// An item keeps the kinds of its latest version alone, through the API and
/// in a package.
///
/// kernel/content-repository#Items with an extended text interaction
/// kernel/content-repository#Interaction of a later version
#[tokio::test]
async fn items_are_listed_by_the_kinds_of_interaction_of_their_latest_versions() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let imported = client
        .import(&package(&[
            (ITEM_TYPE, "q1.xml".to_owned(), item("q1", "Planets", None)),
            (ITEM_TYPE, "q2.xml".to_owned(), listening("q2")),
            ("webcontent", "mars.mp3".to_owned(), String::new()),
        ]))
        .await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let imported = imported.json();
    let root = imported["root"]
        .as_str()
        .expect("the import names its root");
    let held = stimulus("passage", "The red planet");
    let held = held.replace(
        r#"<p><img src="../images/mars.png" alt="A rust-coloured planet"/></p>"#,
        "",
    );
    let created = client
        .create_content(root, "passage.xml", &held, None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());

    let found = client
        .get("/v1/content?interactions=qti-extended-text-interaction,qti-order-interaction")
        .await
        .json();
    assert_eq!(found["data"].as_array().map(Vec::len), Some(1), "{found}");
    assert_eq!(found["data"][0]["qti_identifier"], "q2");
    assert_eq!(
        found["data"][0]["interactions"],
        json!(["qti-media-interaction", "qti-extended-text-interaction"])
    );
    let others = client.get("/v1/content?kind=stimulus").await.json();
    assert_eq!(others["data"][0].get("interactions"), None, "{others}");

    let choice = "interactions=qti-choice-interaction";
    assert_eq!(listed(&tenant, choice).await, [json!(["item", "q1"])]);
    let typed = r#"<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#;
    let q1 = imported["items"][0]["id"]
        .as_str()
        .expect("q1 has an identifier");
    let revised = client
        .create_version(
            q1,
            root,
            "q1.xml",
            &item_of("q1", TEXT_RESPONSE, typed),
            None,
        )
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    assert_eq!(listed(&tenant, choice).await, [] as [Value; 0]);
    let read = item_of("q3", "", "<p>Read this page.</p>");
    let created = client.create_content(root, "q3.xml", &read, None).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let without = client.get("/v1/content?qti_identifier=q3").await.json();
    assert_eq!(without["data"][0]["interactions"], json!([]));

    let many = vec!["qti-choice-interaction"; 31].join(",");
    let too_many = vec![q1; 101].join(",");
    for query in [
        "interactions=choice".to_owned(),
        "interactions=qti-portable-custom-interaction".to_owned(),
        "interactions=qti-choice-interaction:urn:fdc:example.org:graph".to_owned(),
        format!("interactions={many}"),
        "interactions_except=choice".to_owned(),
        format!("interactions_except={many}"),
        "order=title".to_owned(),
        "ids=itm_q1".to_owned(),
        format!("ids={too_many}"),
    ] {
        let refused = client.get(&format!("/v1/content?{query}")).await;
        let field = query.split('=').next();
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
        assert_eq!(refused.json()["errors"][0]["field"].as_str(), field);
    }
}

/// kernel/content-repository#Three objects by their identifiers
/// kernel/content-repository#Item worth more in its second version
/// kernel/content-repository#Item without a maximum
#[tokio::test]
async fn objects_are_listed_by_their_identifiers_an_item_with_its_greatest_score() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let of_at_most = |maximum: u8, identifier: &str| {
        let declared = r#"identifier="SCORE" cardinality="single" base-type="float""#;
        item(identifier, identifier, None).replace(
            declared,
            &format!(r#"{declared} normal-maximum="{maximum}""#),
        )
    };
    let passage = stimulus("passage", "The red planet").replace(
        r#"<p><img src="../images/mars.png" alt="A rust-coloured planet"/></p>"#,
        "",
    );
    let imported = client
        .import(&package(&[
            (ITEM_TYPE, "q1.xml".to_owned(), of_at_most(5, "q1")),
            (ITEM_TYPE, "q2.xml".to_owned(), item("q2", "q2", None)),
            (ITEM_TYPE, "q3.xml".to_owned(), of_at_most(3, "q3")),
        ]))
        .await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let imported = imported.json();
    let root = imported["root"].as_str().expect("a root");
    let created = client
        .create_content(root, "passage.xml", &passage, None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let id = |number: usize| imported["items"][number]["id"].as_str().expect("an item");
    let maxima = async || -> Vec<Value> {
        let ids = [id(0), id(1), id(2), &created.created_id()].join(",");
        let listed = client.get(&format!("/v1/content?ids={ids}")).await.json();
        let listed = listed["data"].as_array().expect("a page").iter();
        listed
            .map(|object| json!([object["qti_identifier"], object.get("maximum_score")]))
            .collect()
    };
    let others = [
        json!(["q2", null]),
        json!(["q3", 3.0]),
        json!(["passage", null]),
    ];
    assert_eq!(
        maxima().await,
        [&[json!(["q1", 5.0])], &others[..]].concat()
    );

    let revised = client
        .create_version(id(0), root, "q1.xml", &of_at_most(10, "q1"), None)
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    let deleted = client.delete(&format!("/v1/content/{}", id(2))).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());

    assert_eq!(
        maxima().await,
        [
            json!(["q1", 10.0]),
            json!(["q2", null]),
            json!(["passage", null])
        ]
    );
    assert_eq!(
        listed(&tenant, &format!("ids={}", id(1))).await,
        [json!(["item", "q2"])]
    );
}

/// The essay has a second version, which processing scores, when the test has
/// a third.
///
/// kernel/content-repository#Test that gains an essay
/// kernel/content-repository#Test scored by a machine
#[tokio::test]
async fn a_test_is_listed_with_who_scores_it_beside_processing() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let scorers = async || -> Vec<Value> {
        let listed = client.get("/v1/content").await.json();
        let listed = listed["data"].as_array().expect("a page").iter();
        listed
            .filter_map(|object| Some(json!([object["title"], object.get("external_scored")?])))
            .collect()
    };
    let root = client.create_root().await;
    let choice = item_ref("I1", "q1.xml");
    let both = [choice.as_str(), &item_ref("I2", "essay.xml")].concat();
    let documents = [
        ("q1.xml", item("q1", "Red planet", None)),
        ("essay.xml", ESSAY.to_owned()),
        ("test.xml", test("planets", &choice)),
    ];
    let ids = client.create_each(&root, documents).await;
    assert_eq!(scorers().await, [json!(["Planets", []])]);

    let short_answer = ESSAY.replace(r#" external-scored="human""#, "");
    let by_machine = test("planets", &both).replace(
        "<qti-test-part",
        r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="float" external-scored="externalMachine"/>
  <qti-test-part"#,
    );
    for (id, path, document, expected) in [
        (
            &ids[2],
            "test.xml",
            test("planets", &both),
            json!(["human"]),
        ),
        (&ids[1], "essay.xml", short_answer, json!(["human"])),
        (&ids[2], "test.xml", by_machine, json!(["externalMachine"])),
    ] {
        let stored = client
            .create_version(id, &root, path, &document, None)
            .await;
        assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
        assert_eq!(scorers().await, [json!(["Planets", expected])], "{path}");
    }
}

/// The package holds the test beside the items it pins.
///
/// kernel/content-repository#Test that gains an essay
#[tokio::test]
async fn an_imported_test_is_listed_with_who_scores_the_items_imported_with_it() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let imported = client.import(&essays(ESSAY, 2)).await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let listed = client.get("/v1/content?kind=test").await.json();
    assert_eq!(listed["data"][0]["external_scored"], json!(["human"]));
}

/// kernel/content-repository#Custom interactions of two types
/// kernel/content-repository#Items beyond the kinds a client knows
#[tokio::test]
async fn items_are_listed_by_the_type_of_a_custom_interaction_and_by_what_else_they_hold() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let custom = |identifier: &str, of_type: &str| {
        let interaction = |response: &str| {
            format!(
                r#"<qti-portable-custom-interaction response-identifier="{response}" custom-interaction-type-identifier="{of_type}" module="graph"><qti-interaction-modules><qti-interaction-module id="graph" primary-path="graph.js"/></qti-interaction-modules><qti-interaction-markup/></qti-portable-custom-interaction>"#
            )
        };
        let declarations = format!(
            "{TEXT_RESPONSE}{}",
            TEXT_RESPONSE.replace("RESPONSE", "SECOND")
        );
        let body = [interaction("RESPONSE"), interaction("SECOND")].concat();
        item_of(identifier, &declarations, &body)
    };
    let graph = "urn:fdc:example.org:graph";
    let plot = "a plot";
    let imported = client
        .import(&package(&[
            (ITEM_TYPE, "q1.xml".to_owned(), item("q1", "Planets", None)),
            (ITEM_TYPE, "q2.xml".to_owned(), listening("q2")),
            (ITEM_TYPE, "q3.xml".to_owned(), custom("q3", graph)),
            (ITEM_TYPE, "q4.xml".to_owned(), custom("q4", plot)),
            (
                ITEM_TYPE,
                "q5.xml".to_owned(),
                item_of("q5", "", "<p>Read this page.</p>"),
            ),
            ("webcontent", "mars.mp3".to_owned(), String::new()),
            ("webcontent", "graph.js".to_owned(), String::new()),
        ]))
        .await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let created = client
        .create_content(
            &client.create_root().await,
            "passage.xml",
            &stimulus("passage", "The red planet").replace(
                r#"<p><img src="../images/mars.png" alt="A rust-coloured planet"/></p>"#,
                "",
            ),
            None,
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());

    let of_graph = format!("qti-portable-custom-interaction:{graph}");
    let found = client.get("/v1/content?qti_identifier=q3").await.json();
    assert_eq!(found["data"][0]["interactions"], json!([of_graph]));
    let found = client.get("/v1/content?qti_identifier=q4").await.json();
    assert_eq!(
        found["data"][0]["interactions"],
        json!([format!("qti-portable-custom-interaction:{plot}")])
    );
    let known = "qti-choice-interaction,qti-extended-text-interaction";
    for (query, items) in [
        (format!("interactions={of_graph}"), vec!["q3"]),
        (
            "interactions=qti-choice-interaction,qti-portable-custom-interaction:a%20plot"
                .to_owned(),
            vec!["q1", "q4"],
        ),
        (
            format!("interactions_except={known}"),
            vec!["q2", "q3", "q4"],
        ),
        (
            format!("interactions_except={known},qti-media-interaction,{of_graph}"),
            vec!["q4"],
        ),
    ] {
        let items: Vec<Value> = items.iter().map(|item| json!(["item", item])).collect();
        assert_eq!(listed(&tenant, &query).await, items, "{query}");
    }
}

/// kernel/content-repository#Items of one package
#[tokio::test]
async fn the_items_of_a_package_are_listed_in_the_order_of_their_paths() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let items = [("items/1.xml", "venus"), ("items/2.xml", "mars")]
        .map(|(path, name)| (ITEM_TYPE, path.to_owned(), item(name, name, None)));
    let imported = tenant.client.import(&package(&items)).await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let (venus, mars) = (json!(["item", "venus"]), json!(["item", "mars"]));
    assert_eq!(listed(&tenant, "").await, [venus.clone(), mars.clone()]);
    assert_eq!(listed(&tenant, "order=newest_first").await, [mars, venus]);
}

/// kernel/content-repository#Newest first
#[tokio::test]
async fn the_newest_content_leads_and_a_page_repeats_nothing_when_more_is_created() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let items: Vec<_> = (1..=60)
        .map(|number| {
            let name = format!("q{number:02}");
            (ITEM_TYPE, format!("{name}.xml"), item(&name, &name, None))
        })
        .collect();
    let imported = client.import(&package(&items)).await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let root = client.create_root().await;
    let newest = client
        .follow_cursors("/v1/content?order=newest_first", 50, async || {
            let created = client
                .create_content(&root, "q61.xml", &item("q61", "q61", None), None)
                .await;
            assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        })
        .await;
    let identifiers: Vec<&str> = newest
        .iter()
        .filter_map(|each| each["qti_identifier"].as_str())
        .collect();
    let expected: Vec<String> = (1..=60)
        .rev()
        .map(|number| format!("q{number:02}"))
        .collect();
    assert_eq!(identifiers, expected);
}

/// kernel/content-repository#Cost that a second version adds
#[tokio::test]
async fn an_item_is_listed_with_what_an_answer_to_its_latest_version_gives() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let of_cost = |cost: &str| {
        let mapping = format!(
            r#"</qti-correct-response><qti-mapping default-value="{cost}"><qti-map-entry map-key="ChoiceB" mapped-value="1"/></qti-mapping>"#
        );
        item("mars", "Mars", None)
            .replace("</qti-correct-response>", &mapping)
            .replace("match_correct", "map_response")
    };
    let created = client
        .create_content(&root, "mars.xml", &of_cost("0"), None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let id = created.created_id();
    let listed = async || {
        let listed = client.get(&format!("/v1/content?ids={id}")).await.json();
        listed["data"][0]["answer_scores"].clone()
    };
    let without = json!([{ "minimum": 0.0, "maximum": 1.0 }]);
    assert_eq!(listed().await, without);

    let revised = client
        .create_version(&id, &root, "mars.xml", &of_cost("-1"), None)
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    let costs = json!([{ "minimum": -1.0, "maximum": 1.0 }]);
    assert_eq!(listed().await, costs);
    for (version, expected) in [(1, without), (2, costs)] {
        let path = format!("/v1/content/{id}/versions/{version}/description");
        assert_eq!(client.get(&path).await.json()["answer_scores"], expected);
    }
}
