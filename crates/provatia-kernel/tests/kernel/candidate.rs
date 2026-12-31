//! What a candidate is shown and may do: the current item, with its stimuli and
//! rubric blocks, from a browser on any origin, and the moves from it.

use std::time::Duration;

use axum::body::Bytes;
use futures_util::future::join_all;
use opentelemetry_proto::tonic::collector::metrics::v1::ExportMetricsServiceRequest;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use opentelemetry_proto::tonic::metrics::v1::number_data_point::Value as Number;
use prost::Message;
use provatia_kernel::configuration::DATABASE_POOL_SIZE;
use provatia_qti::{AssessmentItem, Identifier, Single, VariableValue};
use provatia_qti_runtime::{ItemContent, ItemSession};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::support::documents::{
    ITEM_TYPE, STIMULUS_TYPE, TEST_TYPE, first_asking_nothing, gaps_filled, item, item_ref, notes,
    package, section, section_ref, stimulus, templated_item, test, timed_planets,
};
use crate::support::{
    CandidateAttempt, ORIGIN, ObservedKernel, SCOPES, Tenant, TenantClient, attempt_uuid, choice,
    image_source,
};

/// The counter of the test contents an instance builds, each with the
/// `candidate` view of each of its items.
const BUILDS: &str = "provatia.test_content.builds";

/// The item sessions stored for the attempt, by plan index, as the runtime
/// restores them with their items: the planets test's items, presented in
/// order.
pub(crate) async fn stored_item_sessions(attempt: &CandidateAttempt) -> Vec<ItemSession> {
    let rows: Vec<(i32, Value)> = sqlx::query_as(
        "SELECT plan_index, session FROM item_sessions WHERE attempt_id = $1 ORDER BY plan_index",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_all(&attempt.tenant.database())
    .await
    .expect("the item sessions are read");
    rows.iter()
        .map(|(index, row)| {
            let path = format!("items/item-{}.xml", index + 1);
            let text = String::from_utf8(provatia_service_testing::content::file(&path))
                .expect("the item is UTF-8");
            let item = ItemContent::new(AssessmentItem::read(&text).expect("the item reads"))
                .expect("the runtime runs the item");
            ItemSession::restore(&item, row).expect("a stored item session restores")
        })
        .collect()
}

/// The session stored for the first item of the attempt, whose item is the
/// XML `item`, as the runtime restores it.
pub(crate) async fn stored_session(attempt: &CandidateAttempt, item: &str) -> ItemSession {
    let row: Value = sqlx::query_scalar(
        "SELECT session FROM item_sessions WHERE attempt_id = $1 AND plan_index = 0",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_one(&attempt.tenant.database())
    .await
    .expect("the first item's session is read");
    let item = ItemContent::new(AssessmentItem::read(item).expect("the item reads"))
        .expect("the runtime runs the item");
    ItemSession::restore(&item, &row).expect("a stored item session restores")
}

/// The identifiers of the choices of an item view's markup, in the order
/// shown.
fn choice_order(view: &Value) -> Vec<String> {
    view["markup"]
        .as_str()
        .expect("the markup is given")
        .split("<qti-simple-choice identifier=\"")
        .skip(1)
        .filter_map(|choice| Some(choice.split('"').next()?.to_owned()))
        .collect()
}

/// The package of a test of one item reference, `I1`, to the item
/// [`templated_item`] makes.
fn templated_package() -> Vec<(String, Vec<u8>)> {
    package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("far", &item_ref("I1", "items/far.xml")),
        ),
        (ITEM_TYPE, "items/far.xml".to_owned(), templated_item("far")),
    ])
}

/// The planets package with its test part navigated in linear mode and its
/// item reference `I1` replaced by the XML `first`.
fn linear_planets(first: &str) -> Vec<(String, Vec<u8>)> {
    provatia_service_testing::content::edited(
        "test.xml",
        r#"navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>"#,
        &format!(
            r#"navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      {first}"#
        ),
    )
}

/// The attempt's state and its stored item sessions, which a refused change
/// leaves as they were.
async fn attempt_state(attempt: &CandidateAttempt) -> (Value, Vec<ItemSession>) {
    (
        attempt.follow(None, 0).await,
        stored_item_sessions(attempt).await,
    )
}

/// The largest value of the counter of test contents built in `exports`,
/// the bodies of OTLP/HTTP metric exports, whose sums are cumulative.
fn built(exports: &[Bytes]) -> Option<i64> {
    exports
        .iter()
        .map(|body| {
            ExportMetricsServiceRequest::decode(body.as_ref()).expect("an export is protobuf")
        })
        .flat_map(|request| request.resource_metrics)
        .flat_map(|resource| resource.scope_metrics)
        .flat_map(|scope| scope.metrics)
        .filter(|metric| metric.name == BUILDS)
        .filter_map(|metric| match metric.data {
            Some(Data::Sum(sum)) => Some(sum.data_points),
            _ => None,
        })
        .flatten()
        .filter_map(|point| match point.value {
            Some(Number::AsInt(value)) => Some(value),
            _ => None,
        })
        .max()
}

/// kernel/candidate-session#Retrieving an item
/// kernel/candidate-session#Choice item in progress
#[tokio::test]
async fn the_current_item_is_json_with_markup_revision_responses_moves_and_asset_validity() {
    let attempt = CandidateAttempt::start().await;
    let response = attempt.item().await;
    assert_eq!(
        (response.status, response.content_type()),
        (StatusCode::OK, "application/json")
    );
    let view = response.json();
    assert_eq!(
        (&view["attempt"], &view["item"], &view["revision"]),
        (&json!(attempt.id), &json!("I1"), &json!(0))
    );
    assert_eq!(
        (
            &view["number"],
            &view["last_number"],
            &view["test_part_last_number"]
        ),
        (&json!(1), &Value::Null, &json!(3))
    );
    assert_eq!(view["responses"], json!({ "RESPONSE": { "base": null } }));
    assert_eq!(
        view["moves"],
        json!({
            "next": true,
            "previous": false,
            "items": ["I1", "I2", "I3"],
            "first_number": 1,
            "answered": [],
            "chosen_labels": {},
            "without_interaction": [],
            "closed_unanswered": [],
            "end_test_part": false,
            "end_test": true,
            "next_submits": false,
            "next_needs_response": false,
            "next_ends_test": false
        })
    );
    let valid_seconds = view["asset_urls_valid_seconds"]
        .as_u64()
        .expect("the asset URLs' validity is a whole number of seconds");
    assert!(
        (3600..=7200).contains(&valid_seconds),
        "one hour to two: {valid_seconds}"
    );

    let markup = view["markup"].as_str().expect("the markup is given");
    assert!(
        markup.contains("<qti-choice-interaction") && markup.contains("<qti-prompt>"),
        "{markup}"
    );
    for hidden in [
        "qti-correct-response",
        "qti-response-processing",
        "qti-outcome-declaration",
    ] {
        assert!(
            !markup.contains(hidden),
            "the candidate view holds no {hidden}"
        );
    }
    let loaded = attempt.tenant.client.api.load(image_source(markup)).await;
    assert_eq!(
        (loaded.status, loaded.content_type()),
        (StatusCode::OK, "image/png"),
        "the asset URL loads"
    );

    let observed = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await;
    assert_eq!(
        observed.json()["items_presented"],
        1,
        "the item is presented"
    );
    let again = attempt.item().await.json();
    assert_eq!(
        again["markup"], view["markup"],
        "the item is presented the same way again"
    );
}

/// kernel/candidate-session#Templated item
#[tokio::test]
async fn a_templated_item_shows_the_values_drawn_for_the_attempt_and_not_its_rules() {
    let attempt = CandidateAttempt::start_of_package(&templated_package()).await;
    let view = attempt.item().await.json();
    let markup = view["markup"].as_str().expect("the markup is given");
    let session = stored_session(&attempt, &templated_item("far")).await;
    let Some(VariableValue::Single(Single::Integer(distance))) =
        session.variable(&Identifier::from_static("DISTANCE"))
    else {
        panic!("the session holds the distance drawn");
    };
    assert!(
        markup.contains(&format!("Which planet is {distance} million km away?")),
        "{markup}"
    );
    for hidden in ["qti-template-processing", "qti-random-integer"] {
        assert!(
            !markup.contains(hidden),
            "the candidate view holds no {hidden}"
        );
    }
}

/// kernel/candidate-session#Reloading a shuffled item
#[tokio::test]
async fn a_shuffled_item_shows_its_choices_in_the_same_order_each_time() {
    let attempt = CandidateAttempt::start_of_package(&templated_package()).await;
    let first = choice_order(&attempt.item().await.json());
    let session = stored_session(&attempt, &templated_item("far")).await;
    let (_, shuffled) = session
        .choice_orders()
        .next()
        .expect("the session holds the order of the shuffled choices");
    let stored: Vec<&str> = shuffled.iter().map(Identifier::as_str).collect();
    assert_eq!(first, stored, "the item shows the session's order");
    assert_eq!(choice_order(&attempt.item().await.json()), first);
}

/// A test whose section shuffles its items presents them in one order
/// throughout the attempt, which each request restores from the plan's
/// keys.
#[tokio::test]
async fn a_test_whose_section_shuffles_its_items_keeps_their_order_through_the_attempt() {
    let members: String = ["I1", "I2", "I3", "I4"]
        .iter()
        .map(|reference| item_ref(reference, "items/q1.xml"))
        .collect();
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test(
                "shuffled",
                &format!(r#"<qti-ordering shuffle="true"/>{members}"#),
            ),
        ),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", None),
        ),
    ]))
    .await;
    let view = attempt.item().await.json();
    let order = view["moves"]["items"].clone();
    let first = view["item"].as_str().expect("the view names the item");
    assert_eq!(order[0], first, "the first item presented is current");
    let saved = attempt.save(first, "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let moved = attempt.move_from(first, "next").await.json();
    assert_eq!(
        (&moved["item"], &moved["moves"]["items"]),
        (&order[1], &order)
    );
    let second = order[1].as_str().expect("a key");
    let back = attempt.move_from(second, "previous").await.json();
    assert_eq!(
        (&back["item"], &back["responses"]),
        (&json!(first), &choice("ChoiceB"))
    );
}

/// A section that selects with replacement presents one item reference
/// more than once, each instance named by its key and answered apart, an
/// instance left among them.
#[tokio::test]
async fn each_instance_of_an_item_selected_with_replacement_is_answered_apart() {
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test(
                "repeated",
                &format!(
                    r#"<qti-selection select="3" with-replacement="true"/>{}"#,
                    item_ref("I1", "items/q1.xml")
                ),
            ),
        ),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", None),
        ),
    ]))
    .await;
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["item"], &view["moves"]["items"]),
        (&json!("I1[1]"), &json!(["I1[1]", "I1[2]", "I1[3]"]))
    );
    let saved = attempt.save("I1[1]", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.json()["item"], "I1[1]");
    let moved = attempt.move_to("I1[1]", "I1[3]").await.json();
    assert_eq!(
        (&moved["item"], &moved["responses"]),
        (&json!("I1[3]"), &json!({ "RESPONSE": { "base": null } }))
    );
    let saved = attempt.save("I1[3]", "save-3", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let left = attempt.save("I1[1]", "save-1-again", 1, "ChoiceA").await;
    assert_eq!(
        (left.status, &left.json()["item"], &left.json()["revision"]),
        (StatusCode::OK, &json!("I1[1]"), &json!(2)),
        "{}",
        left.text()
    );
    assert_eq!(attempt.follow(None, 0).await["position"], "I1[3]");
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    let responses: Vec<(&Value, &Value)> = result["items"]
        .as_array()
        .expect("the result lists its items")
        .iter()
        .map(|item| (&item["key"], &item["responses"]["RESPONSE"]))
        .collect();
    assert_eq!(
        responses,
        [
            (
                &json!("I1[1]"),
                &json!({ "base": { "identifier": "ChoiceA" } })
            ),
            (
                &json!("I1[3]"),
                &json!({ "base": { "identifier": "ChoiceA" } })
            ),
        ]
    );
}

/// The candidate view of an item version is built once, and a later
/// retrieval of it, by any attempt, reuses it.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_retrieval_of_an_item_version_does_not_recompute_its_candidate_view() {
    let mut kernel = ObservedKernel::start(
        "PROVATIA_OTLP_ENDPOINT",
        &["content:write", "deliveries:write", "attempts:write"],
    )
    .await;
    let client = &kernel.client;
    let (_, delivery) = client.deliver_planets().await;
    for candidate in ["candidate-1", "candidate-2"] {
        let (attempt, token) = client.start_attempt(&delivery, candidate).await;
        let item = client
            .api
            .send(
                client
                    .api
                    .get(&format!("/v1/attempts/{attempt}/item"), &token),
            )
            .await;
        assert_eq!(item.status, StatusCode::OK);
        assert_eq!(item.json()["item"], "I1");
    }
    kernel.stop().await;

    assert_eq!(
        built(&kernel.collector.bodies("/v1/metrics")),
        Some(1),
        "the test content, with the view of each item, is built once"
    );
}

/// services/api-conventions#Player embedded on another origin
#[tokio::test]
async fn a_page_on_another_origin_may_call_a_candidate_endpoint_and_read_when_to_repeat_it() {
    let attempt = CandidateAttempt::start().await;
    let api = &attempt.tenant.client.api;
    let preflight = api
        .request(
            Method::OPTIONS,
            &format!("/v1/attempts/{}/item", attempt.id),
        )
        .header("origin", ORIGIN)
        .header("access-control-request-method", "GET")
        .header("access-control-request-headers", "authorization");
    let preflight = api.send(preflight).await;
    assert_eq!(preflight.status, StatusCode::NO_CONTENT);
    assert_eq!(preflight.header("access-control-allow-origin"), "*");
    assert!(
        preflight
            .header("access-control-allow-headers")
            .contains("authorization")
    );
    assert!(
        preflight
            .header("access-control-allow-methods")
            .contains("GET")
    );

    let item = attempt.item().await;
    assert_eq!(
        (
            item.status,
            item.header("access-control-allow-origin"),
            item.header("access-control-expose-headers")
        ),
        (StatusCode::OK, "*", "Retry-After")
    );
}

/// kernel/candidate-session#Item with a shared stimulus in a section with a rubric
#[tokio::test]
async fn an_item_presenting_a_stimulus_in_a_section_with_a_rubric_carries_both() {
    let tenant = Tenant::new(&SCOPES).await;
    let attempt = CandidateAttempt::start_of_test(tenant, async |tenant: &Tenant| {
        let client = &tenant.client;
        let root = client.create_root().await;
        let uploaded = client
            .upload(&root, "images/mars.png", "image/png", b"mars", None)
            .await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
        let image = r#"<p><img src="../images/mars.png" alt="Mars"/></p><p>Mars has"#;
        let passage = stimulus("passage", "The red planet").replace("<p>Mars has", image);
        let documents = [
            ("stimuli/passage.xml", passage),
            (
                "items/q1.xml",
                item("q1", "Red planet", Some("../stimuli/passage.xml")),
            ),
            (
                "test.xml",
                test(
                    "planets",
                    &format!(
                        r#"<qti-rubric-block view="candidate" use="instructions">
                             <qti-content-body><p>Read the passage first.</p>Points so far: </qti-content-body>
                             <qti-printed-variable identifier="POINTS"/>
                           </qti-rubric-block>
                           <qti-rubric-block view="scorer" use="scoring">
                             <qti-content-body><p>Accept only Mars.</p></qti-content-body>
                           </qti-rubric-block>
                           {}"#,
                        item_ref("I1", "items/q1.xml")
                    ),
                )
                .replace(
                    "<qti-test-part",
                    r#"<qti-outcome-declaration identifier="POINTS" cardinality="single" base-type="integer"/><qti-test-part"#,
                ),
            ),
        ];
        client.create_each(&root, documents).await[2].clone()
    })
    .await;
    let view = attempt.item().await.json();
    let stimuli = view["stimuli"]
        .as_array()
        .expect("the view lists the stimuli");
    assert_eq!(stimuli.len(), 1, "{view}");
    assert_eq!(stimuli[0]["identifier"], "passage");
    let markup = stimuli[0]["markup"]
        .as_str()
        .expect("a stimulus has markup");
    assert!(
        markup.contains("Mars has two moons, Phobos and Deimos."),
        "{markup}"
    );
    let image = attempt.tenant.client.api.load(image_source(markup)).await;
    assert_eq!((image.status, image.text()), (StatusCode::OK, "mars"));
    let rubric_blocks = view["rubric_blocks"]
        .as_array()
        .expect("the view lists the rubric blocks");
    assert_eq!(rubric_blocks.len(), 1, "{view}");
    let rubric = rubric_blocks[0].as_str().expect("a rubric block is markup");
    assert!(
        rubric.contains("<p>Read the passage first.</p>Points so far: 0</qti-content-body>"),
        "{rubric}"
    );
}

/// The client that observes the attempt is told the title of the question.
///
/// kernel/candidate-session#Titles that tell the answer
/// kernel/candidate-session#Labels that tell the answer
#[tokio::test]
async fn no_answer_to_a_candidate_holds_the_title_of_a_question_or_of_its_passage() {
    let timed = item_ref("I1", "items/moon.xml").replace(
        "/>",
        r#"><qti-time-limits max-time="600"/></qti-assessment-item-ref>"#,
    );
    let question = item("moon", "Answer: Phobos", Some("../stimuli/passage.xml"))
        .replace("The red planet", "Text on Phobos")
        .replace(
            r#"identifier="ChoiceB""#,
            r#"identifier="ChoiceB" label="The key""#,
        );
    let passage = stimulus("passage", "Text on Phobos").replace("<p>", r#"<p label="The key">"#);
    let files = package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &timed)),
        (ITEM_TYPE, "items/moon.xml".to_owned(), question),
        (STIMULUS_TYPE, "stimuli/passage.xml".to_owned(), passage),
    ]);
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &files,
        &json!({ "review_policy": "responses" }),
    )
    .await;
    let view = attempt.view().await;
    let stimulus = view["stimuli"][0]["markup"].as_str();
    assert!(
        stimulus.is_some_and(|markup| markup.contains("Mars has two moons")),
        "{view}"
    );
    assert_eq!(view["remaining_times"][0]["unit"], "item", "{view}");
    let observed = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await;
    assert_eq!(
        observed.json()["remaining_times"][0]["title"],
        "Answer: Phobos",
        "{}",
        observed.text()
    );
    let followed = attempt.follow(None, 0).await;
    let submitted = attempt.submit("I1", 0).await;
    let ended = attempt.end().await;
    for answer in [&submitted, &ended] {
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    }
    let answers = [
        view.to_string(),
        followed.to_string(),
        submitted.text().to_owned(),
        ended.text().to_owned(),
        attempt.review().await.to_string(),
    ];
    assert!(answers[4].contains("qti-prompt"), "{}", answers[4]);
    for answer in answers {
        for told in ["Answer: Phobos", "Text on Phobos", "The key"] {
            assert!(!answer.contains(told), "{told} is in {answer}");
        }
    }
}

/// kernel/candidate-session#Rubric blocks of a section document
#[tokio::test]
async fn an_item_of_a_section_document_carries_the_rubric_blocks_of_the_test_and_the_document() {
    let tenant = Tenant::new(&SCOPES).await;
    let attempt = CandidateAttempt::start_of_test(tenant, async |tenant: &Tenant| {
        let client = &tenant.client;
        let root = client.create_root().await;
        let uploaded = client
            .upload(&root, "images/mars.png", "image/png", b"mars", None)
            .await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
        let documents = [
            ("items/q1.xml", item("q1", "Red planet", None)),
            (
                "sections/moons.xml",
                section(
                    "moons",
                    "Moons",
                    &format!(
                        r#"<qti-rubric-block view="candidate" use="instructions">
                             <qti-content-body><p><img src="../images/mars.png" alt="Mars"/></p></qti-content-body>
                           </qti-rubric-block>
                           {}"#,
                        item_ref("I1", "../items/q1.xml")
                    ),
                ),
            ),
            (
                "test.xml",
                test(
                    "planets",
                    &format!(
                        r#"<qti-rubric-block view="candidate" use="instructions">
                             <qti-content-body><p>Answer every question.</p></qti-content-body>
                           </qti-rubric-block>
                           {}"#,
                        section_ref("M", "sections/moons.xml")
                    ),
                ),
            ),
        ];
        client.create_each(&root, documents).await[2].clone()
    })
    .await;
    let view = attempt.item().await.json();
    let rubric_blocks: Vec<&str> = view["rubric_blocks"]
        .as_array()
        .expect("the view lists the rubric blocks")
        .iter()
        .map(|block| block.as_str().expect("a rubric block is markup"))
        .collect();
    assert_eq!(rubric_blocks.len(), 2, "{view}");
    assert!(
        rubric_blocks[0].contains("Answer every question."),
        "{view}"
    );
    let image = attempt
        .tenant
        .client
        .api
        .load(image_source(rubric_blocks[1]))
        .await;
    assert_eq!((image.status, image.text()), (StatusCode::OK, "mars"));
}

/// kernel/candidate-session#Available moves in a linear part
#[tokio::test]
async fn a_linear_part_offers_only_the_move_forward_and_refuses_the_others() {
    let attempt =
        CandidateAttempt::start_of_package(&linear_planets(&item_ref("I1", "items/item-1.xml")))
            .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let second = attempt.move_from("I1", "next").await.json();
    assert_eq!(
        (&second["item"], &second["moves"]),
        (
            &json!("I2"),
            &json!({
                "next": true,
                "previous": false,
                "items": [],
                "answered": [],
                "chosen_labels": {},
                "without_interaction": [],
                "closed_unanswered": [],
                "end_test_part": false,
                "end_test": true,
                "next_submits": true,
                "next_needs_response": false,
                "next_ends_test": false
            })
        )
    );
    let before = attempt_state(&attempt).await;
    for refused in [
        attempt.move_from("I2", "previous").await,
        attempt.move_to("I2", "I1").await,
    ] {
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::CONFLICT, json!("move_not_available"))
        );
    }
    assert_eq!(attempt_state(&attempt).await, before);
}

/// kernel/candidate-session#Items answered
#[tokio::test]
async fn the_moves_name_the_items_that_hold_a_response() {
    let attempt = CandidateAttempt::start().await;
    let first = attempt.item().await.json();
    assert_eq!(first["moves"]["answered"], json!([]));
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.move_from("I1", "next").await;
    attempt.save("I2", "save-2", 0, "ChoiceB").await;
    let third = attempt.move_from("I2", "next").await.json();
    assert_eq!(
        (&third["item"], &third["moves"]["answered"]),
        (&json!("I3"), &json!(["I1", "I2"]))
    );
    let cleared = attempt
        .save_responses("I1", "save-3", 1, &json!({ "RESPONSE": { "base": null } }))
        .await;
    assert_eq!(cleared.status, StatusCode::OK);
    assert_eq!(
        attempt.item().await.json()["moves"]["answered"],
        json!(["I2"])
    );
}

/// The planets package whose first item's choice interaction, of the class
/// `qti-labels-upper-alpha`, presents the choices `C2`, `C3`, `C1`, and
/// `C4` in that order, and takes `max_choices` of them.
fn labelled_package(max_choices: u32) -> Vec<(String, Vec<u8>)> {
    let cardinality = if max_choices == 1 {
        "single"
    } else {
        "multiple"
    };
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "items/item-1.xml" {
                return (name, bytes);
            }
            let text = String::from_utf8(bytes).expect("the item is UTF-8");
            let start = text.find("<qti-choice-interaction").expect("the item has a choice interaction");
            let end = text.find("</qti-choice-interaction>").expect("the interaction ends");
            let interaction = format!(
                r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="{max_choices}" class="qti-labels-upper-alpha qti-labels-suffix-period">
        <qti-simple-choice identifier="C2">Venus</qti-simple-choice>
        <qti-simple-choice identifier="C3">Mars</qti-simple-choice>
        <qti-simple-choice identifier="C1">Jupiter</qti-simple-choice>
        <qti-simple-choice identifier="C4">Saturn</qti-simple-choice>
      "#
            );
            let text = format!("{}{interaction}{}", &text[..start], &text[end..])
                .replace(
                    r#"identifier="RESPONSE" cardinality="single""#,
                    &format!(r#"identifier="RESPONSE" cardinality="{cardinality}""#),
                )
                .replace("<qti-value>ChoiceB</qti-value>", "<qti-value>C3</qti-value>");
            (name, text.into_bytes())
        })
        .collect()
}

/// kernel/candidate-session#Chosen choice by its label
#[tokio::test]
async fn the_moves_give_the_label_of_the_choice_chosen_as_the_item_shows_it() {
    let attempt = CandidateAttempt::start_of_package(&labelled_package(1)).await;
    attempt.item().await;
    let saved = attempt.save("I1", "save-1", 0, "C3").await.json();
    assert_eq!(saved["chosen_labels"], json!(["B"]));
    let second = attempt.move_from("I1", "next").await.json();
    // A view reads the session of the item it shows, and of no other.
    for view in [second, attempt.view().await] {
        assert_eq!(
            (&view["moves"]["answered"], &view["moves"]["chosen_labels"]),
            (&json!(["I1"]), &json!({ "I1": ["B"] }))
        );
    }
}

/// kernel/candidate-session#Two choices
#[tokio::test]
async fn the_moves_give_the_labels_of_two_choices_in_the_order_presented() {
    let attempt = CandidateAttempt::start_of_package(&labelled_package(2)).await;
    attempt.item().await;
    let saved = attempt
        .save_responses(
            "I1",
            "save-1",
            0,
            &json!({ "RESPONSE": { "list": { "identifier": ["C1", "C2"] } } }),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK);
    let second = attempt.move_from("I1", "next").await.json();
    assert_eq!(
        second["moves"]["chosen_labels"],
        json!({ "I1": ["A", "C"] })
    );
}

/// kernel/candidate-session#Choices without labels
#[tokio::test]
async fn the_moves_give_no_label_of_a_choice_interaction_without_labels() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let second = attempt.move_from("I1", "next").await.json();
    assert_eq!(
        (
            &second["moves"]["answered"],
            &second["moves"]["chosen_labels"]
        ),
        (&json!(["I1"]), &json!({}))
    );
}

/// The test of interpretation INT-124 of the conformance suite.
/// kernel/candidate-session#Item of ten questions among others
/// kernel/candidate-session#Test that states no number
#[tokio::test]
async fn the_moves_number_and_count_the_questions_of_an_item_that_states_several() {
    let attempt = CandidateAttempt::start_of_package(&notes()).await;
    let told = |view: &Value| {
        let moves = &view["moves"];
        (moves["first_number"].clone(), moves["questions"].clone())
    };
    let ten = |answered: usize| json!({ "I2": { "count": 10, "answered": answered } });
    let first = attempt.item().await.json();
    assert_eq!(told(&first), (json!(1), ten(0)));
    let second = attempt.move_to("I1", "I2").await.json();
    assert_eq!(told(&second), (json!(1), ten(0)));
    assert_eq!(
        (
            &second["number"],
            &second["last_number"],
            &second["test_part_last_number"]
        ),
        (&json!(2), &json!(11), &json!(12))
    );
    let saved = attempt
        .save_responses("I2", "save-1", 0, &gaps_filled(3))
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let third = attempt.move_to("I2", "I3").await.json();
    assert_eq!(told(&third), (json!(1), ten(3)));
    let plain = CandidateAttempt::start().await;
    assert_eq!(told(&plain.item().await.json()), (json!(1), Value::Null));
}

/// The planets, the first of whose items stands for no question.
///
/// kernel/candidate-session#Page that asks nothing
#[tokio::test]
async fn an_item_of_no_question_has_a_title_and_no_number() {
    let attempt = CandidateAttempt::start_of_package(&first_asking_nothing()).await;
    let told = |view: &Value| {
        ["number", "last_number", "test_part_last_number"].map(|member| view[member].clone())
    };
    let first = attempt.item().await.json();
    assert_eq!(told(&first), [Value::Null, Value::Null, json!(2)]);
    let second = attempt.move_to("I1", "I2").await.json();
    assert_eq!(told(&second), [json!(1), Value::Null, json!(2)]);
    for view in [first, second] {
        let moves = &view["moves"];
        assert_eq!(
            (&moves["first_number"], &moves["titles"]),
            (&json!(1), &json!({ "I1": "Petunjuk" })),
            "{view}"
        );
    }
}

/// kernel/candidate-session#Page of instructions
#[tokio::test]
async fn the_moves_name_the_items_that_hold_no_interaction() {
    let files = provatia_service_testing::content::edited(
        "items/item-1.xml",
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
        <qti-prompt>Which planet is known as the red planet?</qti-prompt>
        <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
        <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
        <qti-simple-choice identifier="ChoiceC">Jupiter</qti-simple-choice>
      </qti-choice-interaction>"#,
        "<p>Answer the two questions that follow.</p>",
    );
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let first = attempt.item().await.json();
    assert_eq!(
        (
            &first["moves"]["items"],
            &first["moves"]["without_interaction"]
        ),
        (&json!(["I1", "I2", "I3"]), &json!(["I1"]))
    );
}

/// A move forward from the last item of the last test part ends the test,
/// and with it the attempt, which a result records.
///
/// kernel/candidate-session#Last item of a linear test
#[tokio::test]
async fn a_move_out_of_the_last_test_part_completes_the_attempt() {
    let attempt =
        CandidateAttempt::start_of_package(&linear_planets(&item_ref("I1", "items/item-1.xml")))
            .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    // Though a linear part offers no item to move to, it names the current.
    assert_eq!(
        attempt.item().await.json()["moves"]["answered"],
        json!(["I1"])
    );
    for (from, is_last) in [("I1", false), ("I2", true)] {
        let moved = attempt.move_from(from, "next").await;
        assert_eq!(
            (moved.status, &moved.json()["moves"]["next_ends_test"]),
            (StatusCode::OK, &json!(is_last)),
            "past {from}"
        );
    }
    let ended = attempt.move_from("I3", "next").await;
    assert_eq!(
        (ended.status, ended.json()),
        (
            StatusCode::OK,
            json!({
                "attempt": attempt.id,
                "state": "completed",
                "version": 3,
                "position_change": "ended",
                "awaiting_stage": false,
                "remaining_times": [],
                "time_warning_minutes": 5
            })
        )
    );
    assert_eq!(attempt.follow(None, 0).await["state"], "completed");
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        result["test_outcomes"]["SCORE"],
        json!({ "base": { "float": 1.0 } })
    );
}

/// The planets, the third in a second test part, with `limits` as the
/// `qti-time-limits` of the first.
fn planets_in_two_parts(limits: &str) -> Vec<(String, Vec<u8>)> {
    provatia_service_testing::content::edited(
        "test.xml",
        r#"submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>"#,
        &format!(
            r#"submission-mode="individual">{limits}
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="P2" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S2" title="Moons" visible="true">
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>"#
        ),
    )
}

/// kernel/candidate-session#Part held by its minimum time
#[tokio::test]
async fn a_part_that_a_minimum_time_holds_is_offered_its_end_and_refused_it_with_the_seconds() {
    let files = planets_in_two_parts(r#"<qti-time-limits min-time="600"/>"#);
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let moves = attempt.item().await.json()["moves"].take();
    assert_eq!(
        (&moves["end_test_part"], &moves["end_test"]),
        (&json!(true), &json!(false))
    );
    let held = attempt.move_from("I1", "end_test_part").await;
    assert_eq!(
        (held.status, held.code()),
        (StatusCode::CONFLICT, json!("minimum_time_not_elapsed"))
    );
    let seconds = held.json()["seconds_until_allowed"].as_f64();
    assert!(
        seconds.is_some_and(|seconds| seconds > 0.0 && seconds <= 600.0),
        "{seconds:?}"
    );
}

/// A test part navigated in nonlinear mode is left by ending it, which
/// moves the candidate to the first item of the next test part.
///
/// kernel/candidate-session#End of the last part
/// kernel/candidate-session#Items of a second part numbered
#[tokio::test]
async fn ending_a_test_part_moves_the_candidate_to_the_next() {
    let attempt = CandidateAttempt::start_of_package(&planets_in_two_parts("")).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let second = attempt.move_from("I1", "next").await.json();
    assert_eq!(
        (
            &second["moves"]["next"],
            &second["moves"]["first_number"],
            &second["moves"]["end_test_part"]
        ),
        (&json!(false), &json!(1), &json!(true)),
        "the part's last item has no next item, and the part may end"
    );
    let third = attempt.move_from("I2", "end_test_part").await.json();
    assert_eq!(
        (
            &third["item"],
            &third["moves"]["items"],
            &third["moves"]["first_number"],
            &third["moves"]["end_test_part"],
        ),
        (&json!("I3"), &json!(["I3"]), &json!(3), &json!(false)),
        "ending the last part would end the test"
    );
}

/// In a linear part, a move forward follows the branch rule of the item
/// left, and the candidate starts at the first item whose pre-conditions
/// hold; what a rule passes over is not counted, and the last question is
/// told once no rule is ahead.
///
/// kernel/candidate-session#Question of a linear part
/// kernel/candidate-session#Linear part that may pass over an item
#[tokio::test]
async fn a_linear_part_follows_branch_rules_and_pre_conditions() {
    let branching = linear_planets(
        r#"<qti-assessment-item-ref identifier="I1" href="items/item-1.xml">
        <qti-branch-rule target="I3"><qti-base-value base-type="boolean">true</qti-base-value></qti-branch-rule>
      </qti-assessment-item-ref>"#,
    );
    let told = |view: &Value| {
        ["item", "number", "test_part_last_number"].map(|member| view[member].clone())
    };
    let plain = linear_planets(&item_ref("I1", "items/item-1.xml"));
    let attempt = CandidateAttempt::start_of_package(&plain).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let moved = attempt.move_from("I1", "next").await.json();
    assert_eq!(told(&moved), [json!("I2"), json!(2), json!(3)]);

    let attempt = CandidateAttempt::start_of_package(&branching).await;
    assert_eq!(
        told(&attempt.item().await.json()),
        [json!("I1"), json!(1), Value::Null]
    );
    let moved = attempt.move_from("I1", "next").await.json();
    assert_eq!(told(&moved), [json!("I3"), json!(2), json!(2)]);

    let skipping = linear_planets(
        r#"<qti-assessment-item-ref identifier="I1" href="items/item-1.xml">
        <qti-pre-condition><qti-base-value base-type="boolean">false</qti-base-value></qti-pre-condition>
      </qti-assessment-item-ref>"#,
    );
    let attempt = CandidateAttempt::start_of_package(&skipping).await;
    assert_eq!(
        told(&attempt.item().await.json()),
        [json!("I2"), json!(1), json!(2)]
    );
}

/// In a linear part, an item whose session control does not allow skipping
/// holds the candidate until it has a response, and so does a minimum time
/// until it has passed. The first alone is said to wait for a response.
///
/// kernel/candidate-session#Item that may not be skipped
#[tokio::test]
async fn a_linear_part_holds_the_candidate_at_an_item_that_may_not_be_left() {
    let unskippable = linear_planets(
        r#"<qti-assessment-item-ref identifier="I1" href="items/item-1.xml">
        <qti-item-session-control allow-skipping="false"/>
      </qti-assessment-item-ref>"#,
    );
    let attempt = CandidateAttempt::start_of_package(&unskippable).await;
    let moves = attempt.item().await.json()["moves"].take();
    assert_eq!(
        (&moves["next"], &moves["next_needs_response"]),
        (&json!(false), &json!(true))
    );
    let held = attempt.move_from("I1", "next").await;
    assert_eq!(
        (held.status, held.code()),
        (StatusCode::CONFLICT, json!("move_not_available"))
    );
    attempt.save("I1", "save-1", 0, "ChoiceA").await;
    assert_eq!(attempt.item().await.json()["moves"]["next"], true);
    let second = attempt.move_from("I1", "next").await.json();
    assert_eq!(
        (&second["item"], &second["moves"]["next_needs_response"]),
        (&json!("I2"), &json!(false))
    );

    let timed = linear_planets(
        r#"<qti-assessment-item-ref identifier="I1" href="items/item-1.xml">
        <qti-time-limits min-time="600"/>
      </qti-assessment-item-ref>"#,
    );
    let attempt = CandidateAttempt::start_of_package(&timed).await;
    let moves = attempt.item().await.json()["moves"].take();
    assert_eq!(
        (&moves["next"], &moves["next_needs_response"]),
        (&json!(false), &json!(false))
    );
    let held = attempt.move_from("I1", "next").await;
    assert_eq!(
        (held.status, held.code()),
        (StatusCode::CONFLICT, json!("minimum_time_not_elapsed"))
    );
    let seconds = held.json()["seconds_until_allowed"].as_f64();
    assert!(
        seconds.is_some_and(|seconds| seconds > 0.0 && seconds <= 600.0),
        "{seconds:?}"
    );
}

/// The end of the test, and of its last part, before the test's minimum
/// time is refused with the seconds until it has passed, and leaves the
/// attempt as it was; once they have, the end completes the attempt.
///
/// kernel/candidate-session#End before the minimum time
/// kernel/candidate-session#End once the minimum time has passed
#[tokio::test]
async fn an_end_before_the_minimum_time_is_refused_with_the_seconds_left() {
    let timed = timed_planets(r#"<qti-time-limits min-time="600"/>"#, "");
    let attempt = CandidateAttempt::start_with_own_clock(&timed).await;
    attempt.item().await;
    let before = attempt_state(&attempt).await;
    for held in [
        attempt.end().await,
        attempt.move_from("I1", "end_test_part").await,
    ] {
        assert_eq!(
            (held.status, held.code()),
            (StatusCode::CONFLICT, json!("minimum_time_not_elapsed"))
        );
        let seconds = held.json()["seconds_until_allowed"].as_f64();
        assert!(
            seconds.is_some_and(|seconds| seconds > 0.0 && seconds <= 600.0),
            "{seconds:?}"
        );
    }
    assert_eq!(attempt_state(&attempt).await, before);
    attempt.pass(Duration::from_mins(10)).await;
    let ended = attempt.end().await;
    assert_eq!(
        (ended.status, &ended.json()["state"]),
        (StatusCode::OK, &json!("completed"))
    );
}

/// A move of the kind `item` that names no item is refused, naming the
/// member `item`, and leaves the attempt as it was.
#[tokio::test]
async fn a_move_to_an_item_that_names_none_is_refused_naming_item() {
    let attempt = CandidateAttempt::start().await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let before = attempt_state(&attempt).await;
    let moved = attempt.move_from("I1", "item").await;
    assert_eq!(
        (moved.status, moved.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(moved.json()["errors"][0]["field"], "/item");
    assert_eq!(attempt_state(&attempt).await, before);
}

/// kernel/candidate-session#Answer to a move lost
/// kernel/candidate-session#Copy of a move that arrives late
#[tokio::test]
async fn a_move_sent_again_is_answered_with_where_the_candidate_is_and_moves_them_no_further() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let next = async || attempt.move_as("move-1", "I1", "next", None).await;
    let first = next().await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    let again = next().await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
    assert_eq!(again.json()["item"], "I2");
    attempt.move_from("I2", "previous").await;
    let before = attempt_state(&attempt).await;
    let late = next().await;
    assert_eq!(late.status, StatusCode::OK, "{}", late.text());
    assert_eq!(late.json()["item"], "I1");
    assert_eq!(attempt_state(&attempt).await, before);
}

/// A move or a save stated from a position that is no longer the
/// candidate's, or that the navigation does not offer, is refused, and
/// leaves the attempt as it was.
#[tokio::test]
async fn a_move_stated_from_a_position_no_longer_current_is_refused() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let before = attempt_state(&attempt).await;
    let stale = attempt.move_from("I3", "previous").await;
    assert_eq!(
        (stale.status, stale.code()),
        (StatusCode::CONFLICT, json!("stale_position"))
    );
    let unavailable = attempt.move_from("I1", "previous").await;
    assert_eq!(
        (unavailable.status, unavailable.code()),
        (StatusCode::CONFLICT, json!("move_not_available"))
    );
    let not_presented = attempt.save("I3", "save-1", 0, "ChoiceA").await;
    assert_eq!(
        (not_presented.status, not_presented.code()),
        (StatusCode::CONFLICT, json!("item_not_open"))
    );
    assert_eq!(attempt_state(&attempt).await, before);
}

/// kernel/candidate-session#Instance asked for more than it serves
#[tokio::test]
async fn a_candidate_refused_while_a_line_stands_is_asked_to_come_again_much_later() {
    let attempt = CandidateAttempt::start().await;
    let tenant = &attempt.tenant;
    let server = tenant
        .installation()
        .serve_with(&[(DATABASE_POOL_SIZE, "1")])
        .await;
    let client = TenantClient::new(server.url(), tenant.client.credential().to_owned()).await;
    let attempt = attempt.through(&client);
    // Whoever has the one connection waits for the attempt, and everybody else
    // for the connection.
    let database = tenant.database();
    let mut held = database.begin().await.expect("a transaction begins");
    sqlx::query("SELECT FROM attempts FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the attempt is locked");
    let saves = [0, 1, 4, 7].map(|second| {
        let attempt = &attempt;
        async move {
            sleep(Duration::from_secs(second)).await;
            let save = format!("save-{second}");
            attempt.save("I1", &save, 0, "ChoiceA").await
        }
    });
    let path = format!("/v1/attempts/{}", attempt.id);
    let reading = async {
        sleep(Duration::from_secs(12)).await;
        tokio::join!(attempt.item(), client.get(&path))
    };
    let (candidate, other) = tokio::select! {
        _ = join_all(saves) => panic!("some still wait"),
        refused = reading => refused,
    };
    let unavailable = StatusCode::SERVICE_UNAVAILABLE;
    assert_eq!((candidate.status, other.status), (unavailable, unavailable));
    let later: u32 = candidate.header("retry-after").parse().expect("seconds");
    assert!((30..=60).contains(&later), "{later} s");
    assert_eq!(other.header("retry-after"), "1");
}
