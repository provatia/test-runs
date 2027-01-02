//! Importing a package whose QTI identifiers other content of the tenant has:
//! refused, until the import says what the two are to each other.

use std::sync::Arc;

use provatia_service_testing::content::{archive, unpacked};
use provatia_test_cat_engine::{Operation, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::adaptive::{
    CAT_ENGINE_VARIABLES, adaptive_package, adaptive_section, answer_and_move, engine_credentials,
    presented,
};
use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, section,
    section_ref, stimulus, test,
};
use crate::support::{CANDIDATE, CandidateAttempt, Checked, SCOPES, Tenant, TenantClient};

/// The files of a package, by path.
type Files = Vec<(String, Vec<u8>)>;

/// The prefix that keeps the second package apart.
const APART: (&str, &str) = ("identifier_prefix", "B-");

/// What says that a package is of new versions.
const NEW_VERSIONS: (&str, &str) = ("new_versions", "true");

async fn content_tenant() -> Tenant {
    Tenant::new(&["content:read", "content:write"]).await
}

/// A package of the test `exam`, which includes the section document
/// `moons`, whose item `q1`, titled `question`, presents the passage `text1`,
/// titled `passage`.
fn exam(question: &str, passage: &str) -> Files {
    let question = item("q1", question, Some("text1.xml"));
    let members = item_ref("I1", "q1.xml");
    package(&[
        (
            STIMULUS_TYPE,
            "text1.xml".to_owned(),
            stimulus("text1", passage),
        ),
        (ITEM_TYPE, "q1.xml".to_owned(), question),
        (
            SECTION_TYPE,
            "moons.xml".to_owned(),
            section("moons", "Moons", &members),
        ),
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("exam", &section_ref("R", "moons.xml")),
        ),
    ])
}

/// What `import` stored or found, as `[identifier, title, version, unchanged]`
/// of each document: stimuli, items, sections, and tests.
fn stored(import: &Checked) -> Value {
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let import = import.json();
    let unchanged = import["unchanged"].as_array().expect("a list");
    let of_kind = |kind: &str| import[kind].as_array().expect("a list").clone();
    let kinds = ["stimuli", "items", "sections", "tests"];
    let documents = kinds.into_iter().flat_map(of_kind);
    documents
        .map(|it| {
            let is_unchanged = unchanged.contains(&it["id"]);
            json!([
                it["qti_identifier"],
                it["title"],
                it["version"],
                is_unchanged
            ])
        })
        .collect()
}

/// What the refusal of an import says is in use: the count, and each document
/// as `[file, identifier, title, title here, version here]`.
fn in_use(refused: &Checked) -> (Value, Vec<Value>) {
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text());
    let problem = refused.json();
    assert_eq!(problem["code"], "qti_identifier_in_use");
    let listed = problem["identifiers_in_use"]["documents"].as_array();
    let listed = listed.expect("the problem lists them").iter().map(|it| {
        let content = it["content"].as_str().expect("an identifier");
        assert!(content.contains('_'), "{it}");
        json!([
            it["file"],
            it["qti_identifier"],
            it["title"],
            it["content_title"],
            it["version"]
        ])
    });
    (
        problem["identifiers_in_use"]["count"].clone(),
        listed.collect(),
    )
}

/// The document that the tenant of `client` holds of the version of `object`.
async fn document(client: &TenantClient, object: &Value) -> String {
    let id = object["id"].as_str().expect("an identifier");
    let path = format!("/v1/content/{id}/versions/{}", object["version"]);
    client.get(&path).await.text().to_owned()
}

/// kernel/content-repository#Two packages sharing an item identifier
#[tokio::test]
async fn a_package_that_uses_an_identifier_of_another_question_is_refused_naming_both() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let first = client.import_as(&[], &exam("Red planet", "The sky")).await;
    assert_eq!(stored(&first)[1], json!(["q1", "Red planet", 1, false]));
    let held = client.content().await;

    let second = package(&[
        (
            STIMULUS_TYPE,
            "text1.xml".to_owned(),
            stimulus("text1", "The sky"),
        ),
        (
            ITEM_TYPE,
            "q1.xml".to_owned(),
            item("q1", "First king", None),
        ),
    ]);
    for relation in [&[][..], &[("new_versions", "false")]] {
        let refused = client.import_as(relation, &second).await;
        let named = json!(["q1.xml", "q1", "First king", "Red planet", 1]);
        assert_eq!(in_use(&refused), (json!(1), vec![named]));
        assert_eq!(client.content().await, held);
    }
    for (name, value) in [("new_versions", "yes"), ("identifier_prefix", "2-")] {
        let refused = client.import_as(&[(name, value)], &second).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json()["errors"][0]["field"], name);
    }
}

/// kernel/content-repository#Import repeated as something else
#[tokio::test]
async fn an_import_repeated_with_its_key_as_something_else_is_refused() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    stored(&client.import_as(&[], &exam("Red planet", "The sky")).await);
    let import = async |relation: &[(&str, &str)]| {
        let request = client
            .request(Method::POST, "/v1/packages")
            .query(relation)
            .header("content-type", "application/zip")
            .header("idempotency-key", "the-kings")
            .body(archive(&exam("First king", "Old stones")));
        client.send(request).await
    };
    in_use(&import(&[]).await);
    let apart = stored(&import(&[APART]).await);
    for relation in [
        &[][..],
        &[APART, NEW_VERSIONS],
        &[("identifier_prefix", "C-")],
    ] {
        let refused = import(relation).await;
        assert_eq!(refused.json()["code"], "idempotency_key_reused");
    }
    assert_eq!(stored(&import(&[APART]).await), apart);
}

/// kernel/content-repository#More shared identifiers than a problem lists
#[tokio::test]
async fn a_refusal_counts_every_shared_identifier_and_lists_first_what_tells_two_packages_apart() {
    let tenant = content_tenant().await;
    let exam = |title: &str| {
        let items = (0..101).map(|number| {
            let question = item(&format!("q{number}"), &format!("Question {number}"), None);
            let question = question.replace("the red planet", title);
            (ITEM_TYPE, format!("{number}.xml"), question)
        });
        let exam = test("exam", &item_ref("I1", "0.xml")).replacen("Planets", title, 1);
        let passage = stimulus("text", "Text").replace("Mars", title);
        package(
            &items
                .chain([
                    (STIMULUS_TYPE, "text.xml".to_owned(), passage),
                    (TEST_TYPE, "test.xml".to_owned(), exam),
                ])
                .collect::<Vec<_>>(),
        )
    };
    stored(&tenant.client.import_as(&[], &exam("Chemistry")).await);
    let refused = tenant.client.import_as(&[], &exam("History")).await;
    let (count, listed) = in_use(&refused);
    assert_eq!((count, listed.len()), (json!(103), 100));
    assert_eq!(
        listed[0],
        json!(["test.xml", "exam", "History", "Chemistry", 1])
    );
}

/// kernel/content-repository#Other questions of the same names
/// kernel/content-repository#Prefix given again
/// kernel/content-repository#Export of a package kept apart
#[tokio::test]
async fn a_package_kept_apart_by_a_prefix_is_found_again_by_it() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let first = client
        .import_as(&[], &exam("Red planet", "The sky"))
        .await
        .json();
    let kings = exam("First king", "Old stones");
    let apart = client.import_as(&[APART], &kings).await;
    let expected = |versions: [(i32, bool); 4]| {
        let named = [
            ("text1", "Old stones"),
            ("q1", "First king"),
            ("moons", "Moons"),
            ("exam", "Planets"),
        ];
        let named = named.iter().zip(versions);
        let listed = named.map(|((name, title), (version, is_unchanged))| {
            json!([format!("B-{name}"), title, version, is_unchanged])
        });
        listed.collect::<Value>()
    };
    assert_eq!(stored(&apart), expected([(1, false); 4]));
    let apart = apart.json();
    for (kind, path) in [
        ("stimuli", "text1.xml"),
        ("items", "q1.xml"),
        ("sections", "moons.xml"),
        ("tests", "test.xml"),
    ] {
        let (_, text) = kings
            .iter()
            .find(|(name, _)| name == path)
            .expect("the file");
        let text = String::from_utf8_lossy(text);
        let prefixed = text.replacen(" identifier=\"", " identifier=\"B-", 1);
        assert_eq!(document(client, &apart[kind][0]).await, prefixed);
        let before = document(client, &first[kind][0]).await;
        assert!(!before.contains("B-"), "{before}");
    }

    let again = client.import_as(&[APART], &kings).await;
    assert_eq!(stored(&again), expected([(1, true); 4]));
    let corrected: Files = kings
        .iter()
        .cloned()
        .map(|(path, text)| {
            let text = String::from_utf8(text)
                .expect("a text")
                .replace(">ChoiceB<", ">ChoiceA<");
            (path, text.into_bytes())
        })
        .collect();
    let refused = client.import_as(&[APART], &corrected).await;
    let (count, listed) = in_use(&refused);
    assert_eq!(count, json!(3), "the question, its section, and its test");
    assert_eq!(
        listed[2],
        json!(["q1.xml", "B-q1", "First king", "First king", 1])
    );
    let newer = client.import_as(&[APART, NEW_VERSIONS], &corrected).await;
    assert_eq!(
        stored(&newer),
        expected([(1, true), (2, false), (2, false), (2, false)])
    );

    let body = json!({ "test": apart["tests"][0]["id"], "test_version": 2 });
    let exported = client.post_json("/v1/exports", &body, None).await;
    let exported = unpacked(exported.body());
    let unchanged = client.import_as(&[], &exported).await;
    assert_eq!(
        stored(&unchanged),
        expected([(1, true), (2, true), (2, true), (2, true)])
    );
    let elsewhere = content_tenant().await;
    stored(
        &elsewhere
            .client
            .import_as(&[], &exam("Red planet", "The sky"))
            .await,
    );
    let moved = elsewhere.client.import_as(&[], &exported).await;
    assert_eq!(stored(&moved), expected([(1, false); 4]));
}

/// kernel/content-repository#Identifier too long with its prefix
/// kernel/content-repository#Test that names a section document by its own identifier
#[tokio::test]
async fn a_prefix_that_a_package_cannot_bear_is_refused_naming_the_file() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let counting = |section: &str| {
        let counted = format!(
            r#"<qti-outcome-processing><qti-set-outcome-value identifier="SEEN"><qti-number-presented section-identifier="{section}"/></qti-set-outcome-value></qti-outcome-processing>"#
        );
        let declared = r#"<qti-outcome-declaration identifier="SEEN" cardinality="single" base-type="integer"/><qti-test-part "#;
        let mut files = exam("First king", "Old stones");
        for (_, text) in files.iter_mut().filter(|(path, _)| path == "test.xml") {
            let edited = String::from_utf8_lossy(text)
                .replace("<qti-test-part ", declared)
                .replace("</qti-test-part>", &format!("</qti-test-part>{counted}"));
            *text = edited.into_bytes();
        }
        files
    };
    let named = |refused: &Checked| -> Vec<Value> {
        assert_eq!(
            refused.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            refused.text()
        );
        let problem = refused.json();
        assert_eq!(problem["code"], "invalid_content");
        let errors = problem["errors"]
            .as_array()
            .expect("the problem lists errors");
        errors.iter().map(|error| error["file"].clone()).collect()
    };
    let long = "B".repeat(1_023);
    let refused = client
        .import_as(
            &[("identifier_prefix", &long)],
            &exam("First king", "Old stones"),
        )
        .await;
    let files = named(&refused);
    for path in ["text1.xml", "q1.xml", "moons.xml", "test.xml"] {
        assert!(files.contains(&json!(path)), "{}", refused.text());
    }
    let refused = client.import_as(&[APART], &counting("moons")).await;
    assert_eq!(named(&refused), ["test.xml"], "{}", refused.text());
    assert_eq!(client.content().await, json!({ "data": [] }));
    stored(&client.import_as(&[APART], &counting("R")).await);
}

/// kernel/content-repository#Adaptive test kept apart
#[tokio::test]
async fn an_adaptive_test_kept_apart_takes_its_stages_by_its_references() {
    let engine = TestCatEngine::start().await;
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let files = adaptive_package(&[adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])]);
    let import = tenant.client.import_as(&[APART], &files).await;
    assert_eq!(stored(&import)[0][0], "B-Q1");
    let test = import.json()["tests"][0]["id"]
        .as_str()
        .expect("a test")
        .to_owned();
    let credentials = engine_credentials(engine.url().as_str(), &engine);
    let members = json!({ "cat_engine_credentials": [credentials] });
    let delivery = tenant.client.deliver_test_with(&test, &members).await;
    let (id, token) = tenant
        .client
        .start_attempt_with(&delivery, &json!({ "candidate": CANDIDATE }))
        .await;
    let attempt = CandidateAttempt {
        tenant: Arc::new(tenant),
        delivery,
        id,
        token,
    };
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    answer_and_move(&attempt, "Q1").await;
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    let submitted = engine.received_for(Operation::SubmitResults);
    assert_eq!(
        submitted[0].body["assessmentResult"]["itemResult"][0]["identifier"],
        "Q1"
    );
}
