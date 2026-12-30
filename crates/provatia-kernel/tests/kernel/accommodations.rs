//! The PNP document an attempt is started with, and what the candidate is
//! given of it.

use provatia_qti::pnp::{MagnificationScope, PnpDocument, PnpEntry, Support};
use provatia_qti::xml::{self, Element, Node};
use provatia_service_testing::{LogCapture, content};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::attempts::{SCOPES, attempts, delivery};
use crate::support::documents::{
    IMAGE, ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_of, item_ref, package,
    section, section_ref, stimulus, test, timed_planets,
};
use crate::support::{CANDIDATE, CandidateAttempt, Checked, Tenant, intervene, time_left};

/// The namespace of the QTI 3 profile of AccessForAll PNP 3.0, as its XSD
/// declares it.
const PNP: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0";

/// A PNP document whose content is the XML `content`, written from its
/// second line.
fn pnp_document(content: &str) -> String {
    format!("<access-for-all-pnp xmlns=\"{PNP}\">\n{content}\n</access-for-all-pnp>")
}

/// A PNP document that declares the additional testing time of the XML
/// `time`, and whose content is then the XML `rest`.
fn additional_time(time: &str, rest: &str) -> String {
    pnp_document(&format!(
        "  <additional-testing-time>{time}</additional-testing-time>{rest}"
    ))
}

/// Asks `tenant` to start an attempt of `delivery` for [`CANDIDATE`], with
/// the PNP document `document` and the idempotency key `key` when given.
async fn start(
    tenant: &Tenant,
    delivery: &str,
    document: Option<&str>,
    key: Option<&str>,
) -> Checked {
    let body = match document {
        Some(document) => json!({ "candidate": CANDIDATE, "pnp_document": document }),
        None => json!({ "candidate": CANDIDATE }),
    };
    tenant.client.post_attempt_with(delivery, &body, key).await
}

/// The file of the braille card of [`catalog_package`], at its path: "Mars has
/// two moons." in North American Braille ASCII.
const BRAILLE: (&str, &str) = ("braille/moons.brf", ",m>s has two moons4");

/// A package of a test of the item `I1`, on which comments are allowed,
/// whose prompt refers to the catalog `moons`, which holds a card for each
/// of `sign-language`, showing the image [`IMAGE`], `braille`, with the file
/// [`BRAILLE`], and `audio-description`.
fn catalog_package() -> Vec<(String, Vec<u8>)> {
    let braille = BRAILLE.0;
    let item = item_of(
        "moons",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>"#,
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt><span data-catalog-idref="moons">How many moons has Mars?</span></qti-prompt>
      <qti-simple-choice identifier="ChoiceA">One</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Two</qti-simple-choice>
    </qti-choice-interaction>"#,
    )
    .replace(
        "</qti-item-body>",
        &format!(
            r#"</qti-item-body>
  <qti-catalog-info>
    <qti-catalog id="moons">
      <qti-card support="sign-language"><qti-file-href mime-type="image/png">../{IMAGE}</qti-file-href></qti-card>
      <qti-card support="braille"><qti-file-href mime-type="text/plain">../{braille}</qti-file-href></qti-card>
      <qti-card support="audio-description"><qti-html-content>Two small moons.</qti-html-content></qti-card>
    </qti-catalog>
  </qti-catalog-info>"#
        ),
    );
    let members = format!(
        r#"<qti-item-session-control allow-comment="true"/>{}"#,
        item_ref("I1", "items/moons.xml")
    );
    let mut files = package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("moons", &members)),
        (ITEM_TYPE, "items/moons.xml".to_owned(), item),
        ("webcontent", IMAGE.to_owned(), String::new()),
        ("webcontent", BRAILLE.0.to_owned(), BRAILLE.1.to_owned()),
    ]);
    for (path, bytes) in &mut files {
        if path == IMAGE {
            *bytes = provatia_service_testing::content::file(IMAGE);
        }
    }
    files
}

/// The test document `test` with a rubric block for candidates and feedback
/// shown once an item is submitted, each with a catalog.
fn with_catalogs_of_its_own(test: &[u8]) -> Vec<u8> {
    let content = |id: &str| {
        format!(
            r#"<qti-content-body><p data-catalog-idref="{id}">Two questions follow.</p></qti-content-body>
      <qti-catalog-info><qti-catalog id="{id}">
        <qti-card support="sign-language"><qti-html-content>Two questions, signed.</qti-html-content></qti-card>
      </qti-catalog></qti-catalog-info>"#
        )
    };
    let rubric = format!(
        r#"<qti-rubric-block view="candidate" use="instructions">{}</qti-rubric-block>
      <qti-assessment-item-ref "#,
        content("rubric")
    );
    let feedback = format!(
        r#"<qti-test-feedback access="during" outcome-identifier="LEVEL" show-hide="show" identifier="high">{}</qti-test-feedback>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="LEVEL"><qti-base-value base-type="identifier">high</qti-base-value></qti-set-outcome-value>
  </qti-outcome-processing>"#,
        content("feedback")
    );
    std::str::from_utf8(test)
        .expect("the test is text")
        .replace(
            "<qti-test-part ",
            r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/><qti-test-part "#,
        )
        .replace("<qti-assessment-item-ref ", &rubric)
        .replace("</qti-test-part>", &feedback)
        .into_bytes()
}

/// A package of a test of the item `I1`, which presents the shared stimulus
/// `passage`, whose text refers to the catalog `passage-moons`, which holds
/// a card for each of `sign-language` and `braille`.
fn stimulus_catalog_package() -> Vec<(String, Vec<u8>)> {
    let passage = stimulus("passage", "The red planet")
        .replace(
            r#"<p><img src="../images/mars.png" alt="A rust-coloured planet"/></p>"#,
            "",
        )
        .replace(
            "<p>Mars has two moons",
            r#"<p data-catalog-idref="passage-moons">Mars has two moons"#,
        )
        .replace(
            "</qti-stimulus-body>",
            r#"</qti-stimulus-body>
  <qti-catalog-info>
    <qti-catalog id="passage-moons">
      <qti-card support="sign-language"><qti-html-content>Two moons, signed.</qti-html-content></qti-card>
      <qti-card support="braille"><qti-html-content>Mars has two moons.</qti-html-content></qti-card>
    </qti-catalog>
  </qti-catalog-info>"#,
        );
    package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("passage", &item_ref("I1", "items/q1.xml")),
        ),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", Some("../stimuli/passage.xml")),
        ),
        (STIMULUS_TYPE, "stimuli/passage.xml".to_owned(), passage),
    ])
}

/// The candidate session of `attempt`.
async fn candidate_session(attempt: &CandidateAttempt) -> Value {
    let session = attempt.get("/v1/candidate-session", &attempt.token).await;
    assert_eq!(session.status, StatusCode::OK);
    session.json()
}

/// The supports that `attempt`'s candidate session lists as active,
/// offered, and prohibited.
async fn supports(attempt: &CandidateAttempt) -> [Value; 3] {
    let supports = candidate_session(attempt).await["supports"].clone();
    [
        supports["active"].clone(),
        supports["offered"].clone(),
        supports["prohibited"].clone(),
    ]
}

/// The catalog cards that `view`, an item view or an item of a review,
/// carries, each as its document, its catalog, and the support its
/// `qti-card` names.
fn cards(view: &Value) -> Vec<(Value, String, String)> {
    view["catalog_cards"]
        .as_array()
        .expect("the view carries the catalog cards")
        .iter()
        .map(|selected| {
            let card = xml::parse(selected["card"].as_str().expect("a card is XML"))
                .expect("a card is well-formed XML");
            let support = card
                .attribute(None, "support")
                .expect("a card names its support")
                .value
                .clone();
            let catalog = selected["catalog"]
                .as_str()
                .expect("a card names its catalog")
                .to_owned();
            (selected["document"].clone(), catalog, support)
        })
        .collect()
}

/// The catalog cards of `view`, an item view or an item of a review, each
/// as its catalog and its support, all of which come from the item.
fn item_cards(view: &Value) -> Vec<(String, String)> {
    cards(view)
        .into_iter()
        .map(|(document, catalog, support)| {
            assert_eq!(document, json!({ "kind": "item" }), "{view}");
            (catalog, support)
        })
        .collect()
}

/// The asset URL of the file of the first catalog card of `view`.
fn card_file(view: &Value) -> &str {
    let card = view["catalog_cards"][0]["card"].as_str();
    card.expect("the view has a card")
        .split(['>', '<'])
        .find(|text| text.starts_with("/v1/assets/"))
        .expect("the card refers to its file by an asset URL")
}

/// Whether the QTI XML `markup` holds a `qti-catalog-info`.
fn holds_catalog(markup: &Value) -> bool {
    fn holds(element: &Element) -> bool {
        element.name.local == "qti-catalog-info"
            || element.content.iter().any(|node| match node {
                Node::Element(child) => holds(child),
                Node::Text { .. } => false,
            })
    }
    holds(
        &xml::parse(markup.as_str().unwrap_or_else(|| panic!("{markup} is XML")))
            .expect("markup is well-formed XML"),
    )
}

/// Ends `attempt`, lets its delivery's review policy show responses, and
/// returns the review of the attempt.
async fn review(attempt: &CandidateAttempt) -> Value {
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses").await;
    attempt.review().await
}

/// kernel/accommodations#Invalid document
#[tokio::test]
async fn a_start_with_a_pnp_document_violating_its_profile_is_refused_at_the_violation() {
    let (tenant, delivery) = delivery().await;
    let document = pnp_document(
        "  <magnification>
    <all-content zoom-amount=\"large\"/>
  </magnification>",
    );
    let refused = start(&tenant, &delivery, Some(&document), None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let errors = refused.json()["errors"].clone();
    assert_eq!(
        (
            &errors[0]["field"],
            &errors[0]["line"],
            &errors[0]["column"]
        ),
        (&json!("/pnp_document"), &json!(3), &json!(18)),
        "the diagnostic names the place of zoom-amount: {errors}"
    );
    assert_eq!(attempts(&tenant, &delivery).await, Vec::<Value>::new());
}

/// kernel/accommodations#Document too long
#[tokio::test]
async fn a_pnp_document_is_accepted_up_to_the_limit_and_refused_beyond_it() {
    let (tenant, delivery) = delivery().await;
    let padded = |bytes: usize| {
        let empty = pnp_document("<!---->").len();
        pnp_document(&format!("<!--{}-->", "x".repeat(bytes - empty)))
    };
    let refused = start(&tenant, &delivery, Some(&padded(65_537)), None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/pnp_document");
    assert_eq!(attempts(&tenant, &delivery).await, Vec::<Value>::new());
    let longest = padded(65_536);
    assert_eq!(longest.len(), 65_536);
    let started = start(&tenant, &delivery, Some(&longest), None).await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
}

#[tokio::test]
async fn a_stored_document_that_no_longer_reads_is_logged_by_the_places_of_its_violations_alone() {
    let document = pnp_document("  <sign-language xml:lang=\"ase\"/>");
    let attempt =
        CandidateAttempt::start_of_package_with_pnp_document(&content::files(), &document).await;
    sqlx::query("UPDATE attempts SET pnp_document = $1")
        .bind(pnp_document("  <needs-a-scribe/>"))
        .execute(&attempt.tenant.database())
        .await
        .expect("the stored document is replaced");
    let log = LogCapture::start();
    let session = attempt.get("/v1/candidate-session", &attempt.token).await;
    assert_eq!(session.status, StatusCode::INTERNAL_SERVER_ERROR);
    let logged = log
        .record(|record| record["message"] == "stored PNP document cannot be used")
        .await;
    assert_eq!(logged["reason"], "1 violations, at 2:3");
}

/// services/api-conventions#PNP document in a JSON body
#[tokio::test]
async fn an_attempt_started_with_a_pnp_document_carries_it_as_a_string() {
    let (tenant, delivery) = delivery().await;
    let document = pnp_document("  <sign-language xml:lang=\"ase\"/>");
    let started = start(&tenant, &delivery, Some(&document), None).await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    let started = started.json();
    assert_eq!(started["attempt"]["pnp_document"], json!(document));
    let reader = tenant.client_with(&["attempts:read"]).await;
    let retrieved = reader
        .get(&format!(
            "/v1/attempts/{}",
            started["attempt"]["id"]
                .as_str()
                .expect("the attempt has an identifier")
        ))
        .await;
    assert_eq!(retrieved.status, StatusCode::OK, "{}", retrieved.text());
    assert_eq!(retrieved.json()["pnp_document"], json!(document));
    let id = started["attempt"]["id"].as_str().expect("an identifier");
    let ending = tenant
        .client_with(&["attempts:write", "results:read"])
        .await;
    let ended = intervene(&ending, id, "termination", None).await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let results = ending
        .get(&format!("/v1/deliveries/{delivery}/results"))
        .await
        .json();
    assert_eq!(results["data"][0]["pnp_document"], json!(document));
}

/// kernel/attempts#Different PNP document for an open attempt
#[tokio::test]
async fn a_start_for_a_candidate_with_an_open_attempt_ignores_its_pnp_document() {
    let (tenant, delivery) = delivery().await;
    let first = start(&tenant, &delivery, None, None).await;
    assert_eq!(first.status, StatusCode::CREATED);
    let magnification = pnp_document(
        "  <activate-at-initialization-set><magnification/></activate-at-initialization-set>",
    );
    let second = start(&tenant, &delivery, Some(&magnification), None).await;
    assert_eq!(second.status, StatusCode::OK);
    let (first, second) = (first.json(), second.json());
    assert_eq!(second["attempt"]["id"], first["attempt"]["id"]);
    assert_eq!(
        second["attempt"].get("pnp_document"),
        None,
        "{second} has no PNP document"
    );
}

/// services/api-conventions#Key reused with a different body
#[tokio::test]
async fn a_start_repeating_a_key_with_another_pnp_document_or_seconds_is_refused() {
    let (tenant, delivery) = delivery().await;
    let pnp = |language: &str| {
        let document = pnp_document(&format!("  <sign-language xml:lang=\"{language}\"/>"));
        json!({ "candidate": CANDIDATE, "pnp_document": document })
    };
    let seconds =
        |seconds: u32| json!({ "candidate": CANDIDATE, "additional_seconds": { "S1": seconds } });
    for (first, other, key) in [
        (pnp("ase"), pnp("bfi"), "start-pnp"),
        (seconds(300), seconds(600), "start-seconds"),
    ] {
        let started = tenant
            .client
            .post_attempt_with(&delivery, &first, Some(key))
            .await;
        assert!(started.status.is_success(), "{}", started.text());
        let refused = tenant
            .client
            .post_attempt_with(&delivery, &other, Some(key))
            .await;
        assert_eq!(
            (refused.status, refused.code()),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("idempotency_key_reused")
            ),
            "{other}"
        );
    }
}

/// kernel/accommodations#Fixed additional minutes
/// kernel/accommodations#Prohibited additional testing time
///
/// The test of interpretation INT-065 of the conformance suite.
#[tokio::test]
async fn additional_testing_time_adjusts_every_maximum_time_unless_prohibited() {
    let prohibited = "\n  <prohibit-set><additional-testing-time/></prohibit-set>";
    let offered = "\n  <activate-as-option-set><additional-testing-time/></activate-as-option-set>";
    let declared = [
        (
            additional_time("<fixed-minutes>15</fixed-minutes>", ""),
            Some((2_700.0, 1_500.0)),
        ),
        (
            additional_time("<time-multiplier>1.5</time-multiplier>", offered),
            Some((2_700.0, 900.0)),
        ),
        (additional_time("<unlimited/>", ""), None),
        (
            additional_time("<fixed-minutes>15</fixed-minutes>", prohibited),
            Some((1_800.0, 600.0)),
        ),
    ];
    for (document, expected) in declared {
        let tenant = Tenant::new(&SCOPES).await;
        let (_, delivery) = tenant
            .client
            .deliver(&timed_planets(
                r#"<qti-time-limits max-time="1800"/>"#,
                r#"<qti-time-limits max-time="600"/>"#,
            ))
            .await;
        let started = start(&tenant, &delivery, Some(&document), None).await;
        assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
        let attempt = &started.json()["attempt"];
        let left = (time_left(attempt, "planets"), time_left(attempt, "S1"));
        let close = |left: Option<f64>, expected: f64| {
            left.is_some_and(|left| (expected - 10.0..=expected).contains(&left))
        };
        match expected {
            Some((test, section)) => assert!(
                close(left.0, test) && close(left.1, section),
                "{document} leaves {left:?} seconds"
            ),
            None => assert_eq!(left, (None, None), "{document} leaves no maximum time"),
        }
    }
}

/// kernel/accommodations#Multiplier not finite
///
/// The test of interpretation INT-065 of the conformance suite.
#[tokio::test]
async fn additional_testing_time_that_adds_no_time_is_refused() {
    let (tenant, delivery) = delivery().await;
    for time in [
        "<fixed-minutes>-15</fixed-minutes>",
        "<time-multiplier>0.5</time-multiplier>",
        "<time-multiplier>0</time-multiplier>",
        "<time-multiplier>INF</time-multiplier>",
    ] {
        let refused = start(&tenant, &delivery, Some(&additional_time(time, "")), None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{time}"
        );
        assert_eq!(refused.json()["errors"][0]["field"], "/pnp_document");
    }
    assert_eq!(attempts(&tenant, &delivery).await, Vec::<Value>::new());
}

/// kernel/accommodations#Multiplier below 1
#[tokio::test]
async fn a_multiplier_below_1_is_refused_for_a_candidate_with_an_open_attempt() {
    let (tenant, delivery) = delivery().await;
    let first = start(&tenant, &delivery, None, None).await;
    assert_eq!(first.status, StatusCode::CREATED);
    let halved = additional_time("<time-multiplier>0.5</time-multiplier>", "");
    let refused = start(&tenant, &delivery, Some(&halved), None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/pnp_document");
    assert_eq!(attempts(&tenant, &delivery).await.len(), 1);
}

/// kernel/accommodations#Sign language activated
/// kernel/candidate-session#Item with a comment and catalog cards
#[tokio::test]
async fn a_support_activated_at_initialization_is_listed_and_selects_its_cards() {
    let document = pnp_document(
        "  <sign-language xml:lang=\"ase\"/>
  <activate-at-initialization-set><sign-language/></activate-at-initialization-set>",
    );
    let attempt =
        CandidateAttempt::start_of_package_with_pnp_document(&catalog_package(), &document).await;
    assert_eq!(
        supports(&attempt).await,
        [json!(["sign-language"]), json!([]), json!([])]
    );
    assert_eq!(
        candidate_session(&attempt).await["pnp_document"],
        json!(document)
    );
    let view = attempt.item().await.json();
    assert_eq!(view["comments_allowed"], true);
    assert_eq!(
        item_cards(&view),
        [("moons".to_owned(), "sign-language".to_owned())]
    );
    let image = attempt.tenant.client.api.load(card_file(&view)).await;
    assert_eq!(
        (image.status, image.content_type()),
        (StatusCode::OK, "image/png")
    );
    let saved = attempt.comment("I1", "comment-1", 0, "Check units").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let view = attempt.item().await.json();
    assert_eq!(view["comment"], "Check units");
    assert_eq!(
        item_cards(&view),
        [("moons".to_owned(), "sign-language".to_owned())]
    );
}

/// kernel/candidate-session#File of a card that a candidate saves
#[tokio::test]
async fn the_url_of_a_braille_file_ends_in_its_name() {
    let document = pnp_document(
        "  <activate-at-initialization-set><braille/></activate-at-initialization-set>",
    );
    let attempt =
        CandidateAttempt::start_of_package_with_pnp_document(&catalog_package(), &document).await;
    let view = attempt.view().await;
    let url = card_file(&view);
    assert!(url.ends_with("/moons.brf"), "{url}");
    let braille = attempt.tenant.client.api.load(url).await;
    assert_eq!(
        (braille.status, braille.text()),
        (StatusCode::OK, BRAILLE.1)
    );
}

/// kernel/accommodations#Support offered as an option
#[tokio::test]
async fn a_support_offered_as_an_option_is_listed_as_offered_with_its_parameters() {
    let document = pnp_document(
        "  <magnification><all-content zoom-amount=\"2\"/></magnification>
  <activate-as-option-set>
    <magnification/>
    <kxz:illustrated-glossary xmlns:kxz=\"https://example.org/kxz\"/>
  </activate-as-option-set>",
    );
    let attempt =
        CandidateAttempt::start_of_package_with_pnp_document(&catalog_package(), &document).await;
    assert_eq!(
        supports(&attempt).await,
        [
            json!([]),
            json!(["magnification", "ext:illustrated-glossary"]),
            json!([])
        ]
    );
    let returned = candidate_session(&attempt).await["pnp_document"]
        .as_str()
        .map(PnpDocument::read)
        .expect("the candidate session carries the PNP document")
        .expect("the returned PNP document reads");
    let zoom = returned.content.iter().find_map(|entry| match entry {
        PnpEntry::Support(Support::Magnification(magnification)) => match &magnification.scope {
            MagnificationScope::AllContent(amount) => amount.zoom_amount.as_ref(),
            MagnificationScope::Separately { .. } => None,
        },
        _ => None,
    });
    assert_eq!(
        zoom.map(|amount| *amount.value()),
        Some(2.0),
        "the returned document gives all-content a zoom amount of 2"
    );
}

/// kernel/accommodations#Prohibited support
///
/// The test of interpretation INT-023 of the conformance suite.
#[tokio::test]
async fn a_prohibited_support_is_listed_as_prohibited_alone_and_selects_no_card() {
    let document = pnp_document(
        "  <activate-at-initialization-set>
    <sign-language/>
    <audio-description/>
  </activate-at-initialization-set>
  <prohibit-set>
    <calculator-on-screen/>
    <audio-description/>
  </prohibit-set>",
    );
    let attempt =
        CandidateAttempt::start_of_package_with_pnp_document(&catalog_package(), &document).await;
    assert_eq!(
        supports(&attempt).await,
        [
            json!(["sign-language"]),
            json!([]),
            json!(["calculator-on-screen", "audio-description"])
        ]
    );
    assert_eq!(
        item_cards(&attempt.item().await.json()),
        [("moons".to_owned(), "sign-language".to_owned())]
    );
}

/// kernel/accommodations#Cards of a shared stimulus
#[tokio::test]
async fn the_cards_of_a_shared_stimulus_are_selected_and_name_the_stimulus() {
    let document = pnp_document(
        "  <activate-at-initialization-set><sign-language/></activate-at-initialization-set>",
    );
    let attempt = CandidateAttempt::start_of_package_with_pnp_document(
        &stimulus_catalog_package(),
        &document,
    )
    .await;
    let view = attempt.item().await.json();
    assert_eq!(
        cards(&view),
        [(
            json!({ "kind": "stimulus", "index": 0 }),
            "passage-moons".to_owned(),
            "sign-language".to_owned()
        )]
    );
    assert_eq!(view["stimuli"][0]["identifier"], "passage");
    assert!(!holds_catalog(&view["stimuli"][0]["markup"]), "{view}");
}

/// kernel/accommodations#Markup without catalogs
#[tokio::test]
async fn no_markup_returned_to_the_candidate_holds_a_catalog() {
    let document = pnp_document(
        "  <activate-at-initialization-set><sign-language/></activate-at-initialization-set>
  <prohibit-set><audio-description/></prohibit-set>",
    );
    // The test's rubric block and feedback hold a catalog too.
    let mut files = catalog_package();
    for (path, bytes) in &mut files {
        if path == "test.xml" {
            *bytes = with_catalogs_of_its_own(bytes);
        }
    }
    let attempt = CandidateAttempt::start_of_package_with_pnp_document(&files, &document).await;
    let view = attempt.item().await.json();
    for markup in [&view["markup"], &view["rubric_blocks"][0]] {
        assert!(!holds_catalog(markup), "{view}");
    }
    let submitted = attempt.submit("I1", 0).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    let submitted = submitted.json();
    for markup in [&submitted["markup"], &submitted["test_feedback"][0]] {
        assert!(!holds_catalog(markup), "{submitted}");
    }
    let review = review(&attempt).await;
    assert!(!holds_catalog(&review["items"][0]["markup"]), "{review}");
}

/// kernel/accommodations#Cards in a review
#[tokio::test]
async fn a_review_carries_the_cards_the_pnp_document_selects_in_each_item() {
    let document = pnp_document(
        "  <activate-at-initialization-set><sign-language/></activate-at-initialization-set>",
    );
    let attempt =
        CandidateAttempt::start_of_package_with_pnp_document(&catalog_package(), &document).await;
    attempt.item().await;
    let review = review(&attempt).await;
    assert_eq!(
        item_cards(&review["items"][0]),
        [("moons".to_owned(), "sign-language".to_owned())]
    );
    assert_eq!(review["catalog_cards"], json!([]), "{review}");
}

#[tokio::test]
async fn an_attempt_without_a_pnp_document_has_no_supports_and_no_cards() {
    let attempt = CandidateAttempt::start_of_package(&catalog_package()).await;
    let session = candidate_session(&attempt).await;
    assert_eq!(session.get("pnp_document"), None, "{session}");
    assert_eq!(supports(&attempt).await, [json!([]), json!([]), json!([])]);
    let view = attempt.item().await.json();
    assert_eq!(view.get("catalog_cards"), None, "{view}");
    assert!(!holds_catalog(&view["markup"]), "{view}");
    let review = review(&attempt).await;
    assert_eq!(review.get("catalog_cards"), None, "{review}");
    assert_eq!(review["items"][0].get("catalog_cards"), None, "{review}");
}

/// kernel/accommodations#Support the kernel does not act on
#[tokio::test]
async fn the_attempt_and_its_result_return_the_pnp_document_as_sent_and_a_list_none() {
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}",
        pnp_document(
            "  <!-- Agreed with the test centre. -->
  <environment>
    <description>A room without fluorescent lighting</description>
    <breaks>true</breaks>
  </environment>",
        )
    );
    let attempt = CandidateAttempt::start_of_package_with_pnp_document(
        &provatia_service_testing::content::files(),
        &document,
    )
    .await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    for path in [
        format!("/v1/attempts/{}", attempt.id),
        format!("/v1/attempts/{}/result", attempt.id),
    ] {
        let returned = client.get(&path).await;
        assert_eq!(returned.status, StatusCode::OK, "{path}");
        assert_eq!(returned.json()["pnp_document"], json!(document), "{path}");
    }
    let listed = client
        .get(&format!("/v1/deliveries/{}/attempts", attempt.delivery))
        .await;
    assert_eq!(listed.json()["data"][0]["id"], json!(attempt.id));
    assert_eq!(listed.json()["data"][0].get("pnp_document"), None);
}

/// kernel/accommodations#Two parts, two allowances
#[tokio::test]
async fn seconds_given_to_a_unit_take_the_place_of_the_pnp_documents_time_there() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant
        .client
        .deliver(&timed_planets(
            r#"<qti-time-limits max-time="7200"/>"#,
            r#"<qti-time-limits max-time="600"/>"#,
        ))
        .await;
    let body = json!({
        "candidate": CANDIDATE,
        "pnp_document": additional_time("<time-multiplier>2</time-multiplier>", ""),
        "additional_seconds": { "planets": 1800, "S1": 300 },
    });

    let started = tenant
        .client
        .post_attempt_with(&delivery, &body, None)
        .await;

    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    let attempt = &started.json()["attempt"];
    let close = |left: Option<f64>, expected: f64| {
        left.is_some_and(|left| (expected - 10.0..=expected).contains(&left))
    };
    let left = (time_left(attempt, "planets"), time_left(attempt, "S1"));
    assert!(close(left.0, 9_000.0) && close(left.1, 900.0), "{left:?}");
}

#[tokio::test]
async fn seconds_given_to_a_section_of_a_section_document_are_taken() {
    let tenant = Tenant::new(&SCOPES).await;
    let moons = section(
        "moons",
        "Moons",
        &format!(
            r#"<qti-time-limits max-time="600"/>{}"#,
            item_ref("I1", "../items/q1.xml")
        ),
    );
    let files = package(&[
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Mars", None),
        ),
        (SECTION_TYPE, "sections/moons.xml".to_owned(), moons),
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &section_ref("M", "sections/moons.xml")),
        ),
    ]);
    let (_, delivery) = tenant.client.deliver(&files).await;
    let body = json!({ "candidate": CANDIDATE, "additional_seconds": { "moons": 300 } });

    let started = tenant
        .client
        .post_attempt_with(&delivery, &body, None)
        .await;

    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    let left = time_left(&started.json()["attempt"], "moons");
    assert!(
        left.is_some_and(|left| (890.0..=900.0).contains(&left)),
        "{left:?}"
    );
}

/// kernel/accommodations#Unit the test does not hold
#[tokio::test]
async fn seconds_given_to_a_unit_the_test_does_not_hold_are_refused() {
    let (tenant, delivery) = delivery().await;
    let refused = [
        (
            json!({ "candidate": CANDIDATE, "additional_seconds": { "P3": 60 } }),
            "/additional_seconds/P3",
        ),
        (
            json!({ "candidate": CANDIDATE, "additional_seconds": { "S1": -60 } }),
            "/additional_seconds/S1",
        ),
    ];
    for (body, field) in refused {
        let answer = tenant
            .client
            .post_attempt_with(&delivery, &body, None)
            .await;
        assert_eq!(
            (
                answer.status,
                answer.code(),
                &answer.json()["errors"][0]["field"]
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request"),
                &json!(field)
            ),
            "{body}"
        );
    }
    assert_eq!(attempts(&tenant, &delivery).await, Vec::<Value>::new());
}

/// kernel/accommodations#Unit the test does not hold, with an attempt open
#[tokio::test]
async fn seconds_given_to_a_unit_the_test_does_not_hold_are_refused_for_an_open_attempt() {
    let (tenant, delivery) = delivery().await;
    let first = start(&tenant, &delivery, None, None).await;
    assert_eq!(first.status, StatusCode::CREATED);
    let refused = tenant
        .client
        .post_attempt_with(
            &delivery,
            &json!({ "candidate": CANDIDATE, "additional_seconds": { "P3": 60 } }),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(
        refused.json()["errors"][0]["field"],
        "/additional_seconds/P3"
    );
}
