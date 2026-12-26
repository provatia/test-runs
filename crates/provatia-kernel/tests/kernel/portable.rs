//! Portable custom interactions in the item view and the review: their
//! properties, the values of the variables they bind, the asset URLs of
//! their modules, resolved from the root of their item's root, and the
//! state they report, whether the item is imported in a package or created
//! through the API.

use provatia_kernel::id::ItemId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::{ITEM_TYPE, TEST_TYPE, item, item_of, item_ref, package};
use crate::support::{
    BACKENDS, CandidateAttempt, Checked, SCOPES, Tenant, TenantClient, image_source,
};

/// The image the item's body shows, at its path in the root.
const IMAGE: &str = "images/mars.png";

/// The module resolution file of the root, at the path an item names when
/// it names none, which locates the module `graph`.
const RESOLUTION: (&str, &str) = (
    "modules/module_resolution.js",
    r#"{"paths": {"graph": "modules/graph"}}"#,
);

/// The modules of the root, each a module of the AMD format the portable
/// custom interaction API loads.
const MODULES: [&str; 2] = ["modules/graph.js", "modules/axes 2.js"];

/// The text of each module of [`MODULES`].
const MODULE: &str = "define([], function () { return {}; });";

/// The declarations of the graph item: the context variable `REGION`, the
/// integer response, and the template variable `range`, which template
/// processing sets to 4.
const DECLARATIONS: &str = r#"<qti-context-declaration identifier="REGION" cardinality="single" base-type="string">
    <qti-default-value><qti-value>EU</qti-value></qti-default-value>
  </qti-context-declaration>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
  <qti-template-declaration identifier="range" cardinality="single" base-type="integer"/>
  <qti-template-processing>
    <qti-set-template-value identifier="range"><qti-base-value base-type="integer">4</qti-base-value></qti-set-template-value>
  </qti-template-processing>"#;

/// The body of the graph item, at `items/graph.xml`: an image named from
/// the item, and a portable custom interaction binding `range` and
/// `REGION`, whose module `graph` the root's resolution file locates and
/// whose module `axes` it declares at a path from the root.
const BODY: &str = r#"<p><img src="../images/mars.png" alt="A rust-coloured planet"/></p>
  <qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:fdc:example.org:pci:graph" module="graph" data-max-points="3">
    <qti-interaction-modules>
      <qti-interaction-module id="graph"/>
      <qti-interaction-module id="axes" primary-path="modules/axes%202"/>
    </qti-interaction-modules>
    <qti-interaction-markup><div class="graph"/></qti-interaction-markup>
    <qti-template-variable template-identifier="range"/>
    <qti-context-variable identifier="REGION"/>
  </qti-portable-custom-interaction>"#;

/// The graph item.
fn graph_item() -> String {
    item_of("graph", DECLARATIONS, BODY)
}

/// A test whose part, of the session control `control`, holds the item
/// references `I1` to the graph item and `I2` to a choice item.
fn test(control: &str) -> String {
    format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="graphs" title="Graphs">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    {control}
    <qti-assessment-section identifier="S1" title="Graphs" visible="true">
      {}{}
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#,
        item_ref("I1", "items/graph.xml"),
        item_ref("I2", "items/moons.xml"),
    )
}

/// The package of [`test`] with the part's session control `control`, the
/// items it refers to, the root's module resolution file and modules, and
/// the image.
fn graph_package(control: &str) -> Vec<(String, Vec<u8>)> {
    graph_package_resolving(control, &[RESOLUTION])
}

/// The package of [`graph_package`], with the module resolution files
/// `resolution_files`, each at its path, in place of [`RESOLUTION`].
fn graph_package_resolving(
    control: &str,
    resolution_files: &[(&str, &str)],
) -> Vec<(String, Vec<u8>)> {
    let mut resources = vec![
        (TEST_TYPE, "test.xml".to_owned(), test(control)),
        (ITEM_TYPE, "items/graph.xml".to_owned(), graph_item()),
        (
            ITEM_TYPE,
            "items/moons.xml".to_owned(),
            item("moons", "Moons", None),
        ),
        ("webcontent", IMAGE.to_owned(), String::new()),
    ];
    resources.extend(
        resolution_files
            .iter()
            .map(|(path, text)| ("webcontent", (*path).to_owned(), (*text).to_owned())),
    );
    resources.extend(MODULES.map(|module| ("webcontent", module.to_owned(), MODULE.to_owned())));
    package(&resources)
}

/// The URL of the primary location of `module` in `view`, an item with the graph
/// item's interaction, which ends in the path `file` in the root.
fn module_url(view: &Value, module: &str, file: &str) -> String {
    let url = view["portable_custom_interactions"][0]["modules"][module]["primary"]["url"]
        .as_str()
        .expect("the module has a primary URL");
    assert!(
        url.starts_with("/v1/assets/") && url.ends_with(&format!("/{file}")),
        "{url}"
    );
    url.to_owned()
}

/// The graph item's interaction as the item view `view` carries it, the
/// state it reported apart.
fn expected_interaction(view: &Value) -> Value {
    json!({
        "response_identifier": "RESPONSE",
        "properties": { "maxPoints": "3" },
        "template_variables": { "range": { "base": { "integer": 4 } } },
        "context_variables": { "REGION": { "base": { "string": "EU" } } },
        "modules": {
            "axes": {
                "primary": { "url": module_url(view, "axes", "modules/axes%202.js"), "wait_seconds": 7 },
            },
            "graph": {
                "primary": { "url": module_url(view, "graph", "modules/graph.js"), "wait_seconds": 7 },
            },
        },
    })
}

/// Saves `response` as the response of the graph item's interaction and
/// `state` as its state, based on `revision`.
async fn report(
    attempt: &CandidateAttempt,
    save: &str,
    revision: i64,
    (response, state): (i64, &str),
) -> Checked {
    let responses = json!({ "RESPONSE": { "base": { "integer": response } } });
    let states = json!({ "RESPONSE": state });
    attempt
        .save_with_states("I1", (save, revision), &responses, &states)
        .await
}

/// Creates in a new root of `client` the root's module resolution file,
/// modules, and image, as assets.
async fn upload_files(client: &TenantClient) -> String {
    let root = client.create_root().await;
    let files = [
        (RESOLUTION.0, "text/javascript", RESOLUTION.1.as_bytes()),
        (MODULES[0], "text/javascript", MODULE.as_bytes()),
        (MODULES[1], "text/javascript", MODULE.as_bytes()),
        (IMAGE, "image/png", &[][..]),
    ];
    for (path, media_type, bytes) in files {
        let uploaded = client.upload(&root, path, media_type, bytes, None).await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    }
    root
}

/// kernel/candidate-session#Bound template variable
#[tokio::test]
async fn the_item_view_carries_an_interactions_properties_bound_values_and_module_urls() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    let view = attempt.item().await;
    assert_eq!(view.status, StatusCode::OK, "{}", view.text());
    let view = view.json();
    assert_eq!(
        view["portable_custom_interactions"],
        json!([expected_interaction(&view)])
    );
    let markup = view["markup"].as_str().expect("the view has markup");
    assert!(
        !markup.contains("qti-template-processing") && !markup.contains("qti-set-template-value"),
        "{markup}"
    );
}

/// The module location is named from the root of the package, and the
/// image from its item.
///
/// The test of interpretation INT-026 of the conformance suite.
#[tokio::test]
async fn a_module_location_resolves_from_the_root_and_an_image_from_its_item() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    let view = attempt.item().await.json();
    let api = &attempt.tenant.client.api;
    let markup = view["markup"].as_str().expect("the view has markup");
    let image = api.load(image_source(markup)).await;
    assert_eq!(
        (image.status, image.content_type()),
        (StatusCode::OK, "image/png")
    );
    // The markup names a module as its item does, without the extension of
    // its file, which whoever loads it appends.
    let axes = module_url(&view, "axes", "modules/axes%202.js");
    let written = axes.strip_suffix(".js").expect("the file is a script");
    assert!(
        markup.contains(&format!(r#"primary-path="{written}""#)),
        "{markup}"
    );
    for module in [axes, module_url(&view, "graph", "modules/graph.js")] {
        let loaded = api.load(&module).await;
        assert_eq!(
            (loaded.status, loaded.content_type(), loaded.text()),
            (StatusCode::OK, "text/javascript", MODULE),
            "{module}"
        );
    }
}

/// The markup names a module resolution file, whatever its extension, by the
/// URL of the file.
#[tokio::test]
async fn the_markup_names_a_module_resolution_file_by_its_url() {
    let path = "modules/graph.json";
    let item = graph_item().replace(
        "<qti-interaction-modules>",
        &format!(r#"<qti-interaction-modules primary-configuration="{path}">"#),
    );
    let mut files = graph_package_resolving("", &[(path, RESOLUTION.1)]);
    files.retain(|(path, _)| path != "items/graph.xml");
    files.push(("items/graph.xml".to_owned(), item.into_bytes()));
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let view = attempt.item().await.json();
    let markup = view["markup"].as_str().expect("the view has markup");
    let (_, named) = markup
        .split_once(r#"primary-configuration=""#)
        .expect("the markup names the file");
    let (url, _) = named.split_once('"').expect("the attribute ends");
    let loaded = attempt.tenant.client.api.load(url).await;
    assert_eq!(
        (loaded.status, loaded.text()),
        (StatusCode::OK, RESOLUTION.1),
        "{url}"
    );
}

/// kernel/candidate-session#Module waits
#[tokio::test]
async fn each_module_location_is_given_the_wait_of_its_resolution_file_or_7_seconds() {
    let attempt = CandidateAttempt::start_of_package(&graph_package_resolving(
        "",
        &[
            (
                "modules/module_resolution.js",
                r#"{"waitSeconds": 15, "paths": {"graph": "modules/graph"}}"#,
            ),
            (
                "modules/fallback_module_resolution.js",
                r#"{"paths": {"graph": "modules/graph"}}"#,
            ),
        ],
    ))
    .await;
    let view = attempt.item().await.json();
    let graph = module_url(&view, "graph", "modules/graph.js");
    assert_eq!(
        view["portable_custom_interactions"][0]["modules"]["graph"],
        json!({
            "primary": { "url": graph, "wait_seconds": 15 },
            "fallback": { "url": graph, "wait_seconds": 7 },
        })
    );
}

/// kernel/candidate-session#Item that validates responses
#[tokio::test]
async fn the_item_view_states_whether_responses_are_validated() {
    let validated = CandidateAttempt::start_of_package(&graph_package(
        r#"<qti-item-session-control validate-responses="true"/>"#,
    ))
    .await;
    let view = validated.item().await.json();
    assert_eq!(view["validate_responses"], json!(true));
    let unvalidated = CandidateAttempt::start_of_package(&graph_package("")).await;
    let view = unvalidated.item().await.json();
    assert_eq!(view["validate_responses"], json!(false));
}

/// The item view carries the members of "Item view format" and "Further
/// item view members" and no other; catalog cards are absent without a
/// PNP document, and the comment until one is saved.
#[tokio::test]
async fn the_item_view_carries_no_other_member() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    let view = attempt.item().await.json();
    let mut members: Vec<&str> = view
        .as_object()
        .expect("the view is an object")
        .keys()
        .map(String::as_str)
        .collect();
    members.sort_unstable();
    assert_eq!(
        members,
        [
            "answer_final_once_chosen",
            "asset_urls_valid_seconds",
            "attempt",
            "awaiting_stage",
            "comments_allowed",
            "end_waits_for_answers",
            "item",
            "item_state",
            "markup",
            "moves",
            "number",
            "portable_custom_interactions",
            "position",
            "position_change",
            "remaining_times",
            "responses",
            "revision",
            "rubric_blocks",
            "state",
            "stimuli",
            "submission_mode",
            "test_feedback",
            "test_part_last_number",
            "time_warning_minutes",
            "validate_responses",
            "version",
        ]
    );
}

/// kernel/candidate-session#State after navigation
#[tokio::test]
async fn an_interactions_state_and_response_are_returned_after_navigation() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = report(
        &attempt,
        "save-1",
        0,
        (3, r#"{"points":[[1,2],[3,4],[5,6]]}"#),
    )
    .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(attempt.move_from("I1", "next").await.status, StatusCode::OK);
    assert_eq!(attempt.item().await.json()["item"], json!("I2"));
    assert_eq!(
        attempt.move_from("I2", "previous").await.status,
        StatusCode::OK
    );
    let view = attempt.item().await.json();
    let mut interaction = expected_interaction(&view);
    interaction["state"] = json!(r#"{"points":[[1,2],[3,4],[5,6]]}"#);
    assert_eq!(view["portable_custom_interactions"], json!([interaction]));
    assert_eq!(
        view["responses"]["RESPONSE"],
        json!({ "base": { "integer": 3 } }),
        "the interaction's response is recorded and returned with the item"
    );
}

/// kernel/candidate-session#Oversized state
#[tokio::test]
async fn a_state_over_64_kib_is_refused_and_the_previous_state_kept() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = report(&attempt, "save-1", 0, (3, "three points")).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let oversized = "x".repeat(65_537);
    let refused = report(&attempt, "save-2", 1, (4, &oversized)).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(
        refused.json()["errors"][0]["field"],
        json!("/states/RESPONSE")
    );
    let kept = attempt.item().await.json();
    assert_eq!(
        (
            &kept["portable_custom_interactions"][0]["state"],
            &kept["responses"]["RESPONSE"]
        ),
        (&json!("three points"), &json!({ "base": { "integer": 3 } }))
    );
    let largest = report(&attempt, "save-3", 1, (4, &oversized[1..])).await;
    assert_eq!(
        largest.status,
        StatusCode::OK,
        "a state of 64 KiB is stored"
    );
    let view = attempt.item().await.json();
    assert_eq!(
        view["portable_custom_interactions"][0]["state"],
        json!(&oversized[1..])
    );
}

/// kernel/review#Item with a portable custom interaction reviewed
#[tokio::test]
async fn a_reviewed_item_carries_its_interactions_with_the_state_they_reported() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = report(&attempt, "save-1", 0, (3, "three points")).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses").await;
    let review = attempt.review().await;
    let reviewed = &review["items"][0];
    let mut interaction = expected_interaction(reviewed);
    interaction["state"] = json!("three points");
    assert_eq!(
        reviewed["portable_custom_interactions"],
        json!([interaction])
    );
}

/// A state reported for a response no interaction is bound to is refused,
/// and the item's state stays as it was.
#[tokio::test]
async fn a_state_of_a_response_no_interaction_is_bound_to_is_refused() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let states = json!({ "SCORE": "three points" });
    let refused = attempt
        .save_with_states("I1", ("save-1", 0), &json!({}), &states)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], json!("/states/SCORE"));
    assert_eq!(attempt.item().await.json()["revision"], json!(0));
}

/// A state that is not a string is refused, naming its response.
#[tokio::test]
async fn a_state_that_is_not_a_string_is_refused_naming_its_response() {
    let attempt = CandidateAttempt::start_of_package(&graph_package("")).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let states = json!({ "GRAPH": 3 });
    let refused = attempt
        .save_with_states("I1", ("save-1", 0), &json!({}), &states)
        .await;
    assert_eq!(
        (refused.status, &refused.json()["errors"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            &json!([{ "field": "/states/GRAPH", "detail": "must be a string" }])
        )
    );
}

/// kernel/content-repository#Item created beside its modules
///
/// An item created through the API resolves its modules among the assets
/// of its root as an imported item does, its resolution file read from the
/// object store.
///
/// The test of interpretation INT-026 of the conformance suite.
#[tokio::test]
async fn an_item_created_through_the_api_resolves_its_modules_from_its_root_on_each_backend() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &SCOPES).await;
        let attempt = CandidateAttempt::start_of_test(tenant, async |tenant: &Tenant| {
            let client = &tenant.client;
            let root = upload_files(client).await;
            let documents = [
                ("items/graph.xml", graph_item()),
                ("items/moons.xml", item("moons", "Moons", None)),
                ("test.xml", test("")),
            ];
            client.create_each(&root, documents).await[2].clone()
        })
        .await;
        let view = attempt.item().await.json();
        assert_eq!(
            view["portable_custom_interactions"],
            json!([expected_interaction(&view)]),
            "{backend:?}"
        );
    }
}

/// kernel/content-repository#Item created without its modules
///
/// An item whose module has no location among its root's files is refused,
/// naming each such module.
#[tokio::test]
async fn an_item_naming_a_module_its_root_does_not_resolve_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let uploaded = client.upload(&root, IMAGE, "image/png", b"", None).await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    let refused = client
        .create_content(&root, "items/graph.xml", &graph_item(), None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let errors = refused.json()["errors"].clone();
    assert_eq!(
        errors,
        json!([
            { "file": "items/graph.xml", "detail": "module axes has no location that is a file of the package" },
            { "file": "items/graph.xml", "detail": "module graph has no location that is a file of the package" },
        ])
    );
}

/// An item with a portable custom interaction is deleted with the module
/// locations stored for it.
#[tokio::test]
async fn an_item_is_deleted_with_its_module_locations() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = upload_files(client).await;
    let created = client
        .create_content(&root, "items/graph.xml", &graph_item(), None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let item = created.json()["id"]
        .as_str()
        .expect("the item has an identifier")
        .parse::<ItemId>()
        .expect("the item's identifier is an item identifier");
    // No endpoint lists an item's module locations.
    let locations = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM item_modules WHERE item_id = $1")
            .bind(item.uuid())
            .fetch_one(&tenant.database())
            .await
            .expect("the item's module locations are counted")
    };
    assert_eq!(locations().await, 2, "each module's location is stored");
    let deleted = client
        .send(client.request(Method::DELETE, &format!("/v1/content/{item}")))
        .await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
    assert_eq!(locations().await, 0);
}

/// kernel/content-repository#Module resolution files past 1 MiB
#[tokio::test]
async fn an_item_naming_resolution_files_of_more_than_1_mib_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = upload_files(client).await;
    let padded = format!("{}{}", RESOLUTION.1, " ".repeat(600_000));
    for path in ["modules/first.js", "modules/second.js"] {
        let uploaded = client
            .upload(&root, path, "text/javascript", padded.as_bytes(), None)
            .await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    }
    let item = graph_item().replace(
        "<qti-interaction-modules>",
        r#"<qti-interaction-modules primary-configuration="modules/first.js" secondary-configuration="modules/second.js">"#,
    );
    let refused = client
        .create_content(&root, "items/graph.xml", &item, None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    assert_eq!(
        refused.json()["errors"],
        json!([{ "file": "modules/second.js", "detail": "the file that passes the 1 MiB" }])
    );
}
