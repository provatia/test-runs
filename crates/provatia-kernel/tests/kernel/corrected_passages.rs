//! A passage corrected after a delivery was created, and who reads it once
//! the delivery is rescored with the version of the test that pins it.

use std::sync::Arc;

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::rescoring::{delivery, rescored, result};
use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, section,
    section_ref, stimulus, test,
};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{CandidateAttempt, Checked, Tenant};

/// The passage, which says that Mars has `what`.
pub(crate) fn passage(what: &str) -> String {
    stimulus("passage", "Mars").replace("two moons, Phobos and Deimos", what)
}

/// The test of the questions at `one` and `two`.
pub(crate) fn planets(one: &str, two: &str) -> String {
    test("planets", &(item_ref("I1", one) + &item_ref("I2", two)))
}

/// The documents of a passage that says that Mars has `what` and of two
/// questions about it, and `others`.
pub(crate) fn questions(
    what: &str,
    others: &[(&'static str, &str, String)],
) -> Vec<(&'static str, String, String)> {
    let question = |name: &str| {
        let document = item(name, name, Some("p.xml"));
        (ITEM_TYPE, format!("{name}.xml"), document)
    };
    let mut documents = vec![
        (STIMULUS_TYPE, "p.xml".to_owned(), passage(what)),
        question("one"),
        question("two"),
    ];
    documents.extend(
        others
            .iter()
            .map(|(kind, path, document)| (*kind, (*path).to_owned(), document.clone())),
    );
    documents
}

/// The package of a test of two questions about the passage that says that
/// Mars has `what`.
fn about(what: &str) -> Vec<(String, Vec<u8>)> {
    let whole = planets("one.xml", "two.xml");
    package(&questions(what, &[(TEST_TYPE, "test.xml", whole)]))
}

/// An attempt of a delivery of the package [`about`] two moons, and the answer
/// to its import.
async fn started() -> (CandidateAttempt, Value) {
    started_of(&about("two moons")).await
}

/// An attempt of a delivery of the test of the package of `files`, and the
/// answer to its import.
pub(crate) async fn started_of(files: &[(String, Vec<u8>)]) -> (CandidateAttempt, Value) {
    let tenant = Arc::new(Tenant::new(&EVERY_SCOPE).await);
    let import = tenant.client.import(files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let import = import.json();
    let delivery = tenant.client.deliver_test(id(&import, "tests", 0)).await;
    let attempt = CandidateAttempt::start_through(tenant, &delivery, "first").await;
    (attempt, import)
}

/// The identifier of the document at `index` of the `kind` that `import`
/// lists.
pub(crate) fn id<'v>(import: &'v Value, kind: &str, index: usize) -> &'v str {
    import[kind][index]["id"].as_str().expect("an identifier")
}

/// Stores `document` as the next version of `content` at `path` of `root`.
pub(crate) async fn revise(
    attempt: &CandidateAttempt,
    content: &str,
    at: (&str, &str),
    document: &str,
) {
    let client = &attempt.tenant.client;
    let stored = client
        .create_version(content, at.0, at.1, document, None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
}

/// Asks to rescore the delivery of `attempt` with `body`.
pub(crate) async fn rescore(attempt: &CandidateAttempt, body: &Value) -> Checked {
    let path = format!("/v1/deliveries/{}/rescoring", attempt.delivery);
    attempt.tenant.client.post_json(&path, body, None).await
}

/// [`rescore`], which the kernel accepts, once the rescoring numbered `ended`
/// of the tenant's has ended.
pub(crate) async fn rescore_once(attempt: &CandidateAttempt, body: &Value, ended: usize) {
    let accepted = rescore(attempt, body).await;
    assert_eq!(accepted.status, StatusCode::ACCEPTED, "{}", accepted.text());
    rescored(&attempt.tenant.client, ended).await;
}

/// The corrected content of the delivery of `attempt`: of each, its kind,
/// version, scoring, items, stimuli, and differences.
async fn corrected(attempt: &CandidateAttempt) -> Vec<Value> {
    let path = format!("/v1/deliveries/{}/corrected-content", attempt.delivery);
    let page = attempt.tenant.client.get(&path).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.text());
    page.json()["data"]
        .as_array()
        .expect("the page's data")
        .iter()
        .map(|row| {
            json!([
                row["kind"],
                row["version"],
                row["scoring"],
                row["items"],
                row["stimuli"],
                row["differences"]
            ])
        })
        .collect()
}

/// The row of a version of the passage that no version of the test pins, which
/// `differences` keep from being taken.
fn waiting(version: u32, differences: &Value) -> Value {
    json!(["stimulus", version, null, null, null, differences])
}

/// What Mars has by the first stimulus of `item`, the view of an item.
pub(crate) fn told(item: &Value) -> String {
    let markup = item["stimuli"][0]["markup"].as_str().expect("a passage");
    let (_, told) = markup.split_once("Mars has ").expect("what Mars has");
    told.split('.').next().unwrap_or_default().to_owned()
}

/// What Mars has by the passage beside each of the two questions of
/// `attempt`, which is at the first and is there again.
pub(crate) async fn read(attempt: &CandidateAttempt) -> [String; 2] {
    let first = told(&attempt.view().await);
    attempt.move_from("I1", "next").await;
    let second = told(&attempt.view().await);
    attempt.move_from("I2", "previous").await;
    [first, second]
}

/// kernel/results#Passage corrected after a candidate began
#[tokio::test]
async fn whoever_starts_after_the_rescoring_reads_the_corrected_passage() {
    let (ended, import) = started().await;
    ended.set_review_policy("responses").await;
    let open = ended.start_for("open").await;
    assert_eq!(read(&ended).await, ["two moons"; 2]);
    assert_eq!(ended.end().await.status, StatusCode::OK);
    let client = &ended.tenant.client;
    let before = result(client, &ended).await;

    let root = import["root"].as_str().expect("a root");
    let corrected = passage("three moons");
    let stimulus = id(&import, "stimuli", 0);
    revise(&ended, stimulus, (root, "p.xml"), &corrected).await;
    let whole = planets("one.xml", "two.xml");
    revise(&ended, id(&import, "tests", 0), (root, "test.xml"), &whole).await;
    let meanwhile = ended.start_for("meanwhile").await;
    rescore_once(&ended, &json!({ "test_version": 2 }), 1).await;

    let later = ended.start_for("later").await;
    assert_eq!(read(&later).await, ["three moons"; 2]);
    for begun in [&open, &meanwhile] {
        assert_eq!(read(begun).await, ["two moons"; 2]);
    }
    assert_eq!(open.end().await.status, StatusCode::OK);
    for attempt in [&ended, &open] {
        let path = format!("/v1/attempts/{}/result/items/I1?view=scorer", attempt.id);
        let viewed = client.get(&path).await;
        assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
        assert_eq!(told(&viewed.json()), "two moons");
        assert_eq!(told(&attempt.review().await["items"][0]), "two moons");
    }
    let after = result(client, &ended).await;
    assert_eq!(
        (&after["revision"], &after["scored_test_version"]),
        (&json!(2), &json!(2))
    );
    for same in ["items", "test_outcomes", "status"] {
        assert_eq!(after[same], before[same], "{same}");
    }
}

/// An import stores the questions about the passage anew, in its own root, and
/// the delivery keeps those it delivers.
///
/// kernel/results#Passage corrected by an import
#[tokio::test]
async fn a_passage_that_an_import_corrected_is_read_beside_the_questions_delivered() {
    let (begun, _) = started().await;
    let client = &begun.tenant.client;
    let import = client
        .import(&package(&questions("three moons", &[])))
        .await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let goes_with_test = json!([{ "kind": "passage" }]);
    assert_eq!(corrected(&begun).await, [waiting(2, &goes_with_test)]);
    let import = client.import(&about("three moons")).await;
    assert_eq!(import.json()["tests"][0]["version"], 2, "{}", import.text());
    rescore_once(&begun, &json!({ "test_version": 2 }), 1).await;

    let later = begun.start_for("later").await;
    assert_eq!(read(&later).await, ["three moons"; 2]);
    assert_eq!(read(&begun).await, ["two moons"; 2]);
    let delivered = delivery(client, &begun).await;
    assert_eq!(delivered["replacements"], json!([]), "{delivered}");
}

/// kernel/results#Passage put back
#[tokio::test]
async fn a_passage_put_back_is_named_as_the_earlier_version_that_it_is() {
    let (begun, first) = started().await;
    let client = &begun.tenant.client;
    let passage = id(&first, "stimuli", 0);
    let path = format!("/v1/deliveries/{}/corrected-content", begun.delivery);
    let listed = async |files: &[(String, Vec<u8>)]| {
        let import = client.import(files).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
        let rows = client.get(&path).await.json()["data"].take();
        assert_eq!(rows.as_array().map(Vec::len), Some(1), "{rows}");
        rows[0].clone()
    };
    let whole = listed(&about("three moons")).await;
    let brought = json!([{ "stimulus": passage, "version": 2, "title": "Mars" }]);
    assert_eq!(whole["stimuli"], brought);
    rescore_once(&begun, &json!({ "test_version": 2 }), 1).await;

    let alone = listed(&package(&questions("two moons", &[]))).await;
    let expected = (&json!("stimulus"), &json!(3), &json!(1));
    assert_eq!(
        (
            &alone["kind"],
            &alone["version"],
            &alone["restored_version"]
        ),
        expected
    );
    let whole = listed(&about("two moons")).await;
    let brought =
        json!([{ "stimulus": passage, "version": 3, "title": "Mars", "restored_version": 1 }]);
    assert_eq!(whole["stimuli"], brought);
}

/// The scoring of the version that brings the passage is in force.
///
/// kernel/results#Passage brought by a test whose scoring was put back
#[tokio::test]
async fn a_test_that_brings_a_passage_is_not_named_as_replaced_where_its_scoring_is_in_force() {
    let (begun, first) = started().await;
    let client = &begun.tenant.client;
    let (tests, root) = (id(&first, "tests", 0), first["root"].as_str());
    let root = root.expect("a root");
    let whole = planets("one.xml", "two.xml");
    let weight =
        r#"href="one.xml"><qti-weight identifier="W" value="2"/></qti-assessment-item-ref>"#;
    let weighed = whole.replacen(r#"href="one.xml"/>"#, weight, 1);
    assert_ne!(weighed, whole);
    for (version, document) in [(2, &weighed), (3, &whole)] {
        revise(&begun, tests, (root, "test.xml"), document).await;
        let body = json!({ "test_version": version });
        rescore_once(&begun, &body, version - 1).await;
    }

    let import = client.import(&about("three moons")).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let path = format!("/v1/deliveries/{}/corrected-content", begun.delivery);
    let listed = client.get(&path).await.json();
    let [brings] = &listed["data"].as_array().expect("the page's data")[..] else {
        panic!("the test alone is listed: {listed}");
    };
    assert_eq!(brings["stimuli"][0]["version"], 2, "{brings}");
    assert_eq!(
        (brings.get("restored_version"), brings.get("replaced_by")),
        (None, None)
    );
}

/// kernel/results#Replacement that presents another stimulus
/// kernel/results#Question corrected with a passage of its own
/// kernel/results#Question that a later test holds as it was
#[tokio::test]
async fn a_question_about_another_passage_comes_with_the_test_that_pins_both() {
    let (begun, import) = started().await;
    let client = &begun.tenant.client;
    let root = import["root"].as_str().expect("a root");
    let craters = stimulus("craters", "Craters").replace("two moons, Phobos and Deimos", "craters");
    let created = client.create_content(root, "q.xml", &craters, None).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let one = id(&import, "items", 0);
    let about_craters = |title: &str| item("one", title, Some("q.xml"));
    revise(&begun, one, (root, "one.xml"), &about_craters("Craters")).await;

    let alone = |version: i64| json!({ "item": one, "version": version });
    let refused = rescore(&begun, &alone(2)).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let refused = refused.json();
    assert_eq!(refused["errors"][0]["field"], "/version", "{refused}");

    let planets_id = id(&import, "tests", 0);
    let whole = planets("one.xml", "two.xml");
    revise(&begun, planets_id, (root, "test.xml"), &whole).await;
    rescore_once(&begun, &json!({ "test_version": 2 }), 1).await;
    let expected = ["craters", "two moons"];
    let second = begun.start_for("second").await;
    assert_eq!(read(&second).await, expected);

    revise(
        &begun,
        one,
        (root, "one.xml"),
        &about_craters("The craters"),
    )
    .await;
    rescore_once(&begun, &alone(3), 2).await;
    let third = begun.start_for("third").await;
    assert_eq!(read(&third).await, expected);

    // A test that pins the first question as it was, about the first passage.
    let items = json!([{ "item": one, "version": 1 }, { "item": id(&import, "items", 1) }]);
    let placed = json!({ "items": items });
    let placed = client.post_json("/v1/roots", &placed, None).await;
    let (other, placed) = (placed.created_id(), placed.json());
    let [first, last] = [0, 1].map(|index| placed["items"][index]["path"].as_str());
    let whole = planets(first.expect("a path"), last.expect("a path"));
    revise(&begun, planets_id, (&other, "test.xml"), &whole).await;
    rescore_once(&begun, &json!({ "test_version": 3 }), 3).await;
    let fourth = begun.start_for("fourth").await;
    assert_eq!(read(&fourth).await, expected);
    assert_eq!(read(&begun).await, ["two moons"; 2]);
}

/// kernel/results#Passage corrected, pinned, and taken
/// kernel/results#Passage beside a test with other questions
/// kernel/results#Passage of a closed delivery
#[tokio::test]
async fn a_corrected_passage_is_listed_until_whoever_starts_reads_it() {
    let (begun, import) = started().await;
    let root = import["root"].as_str().expect("a root");
    let [passage_id, planets_id] = ["stimuli", "tests"].map(|kind| id(&import, kind, 0));
    let correct = async |what: &str| {
        revise(&begun, passage_id, (root, "p.xml"), &passage(what)).await;
    };
    assert_eq!(corrected(&begun).await, [json!(null); 0]);

    correct("three moons").await;
    let goes_with_test = json!([{ "kind": "passage" }]);
    assert_eq!(corrected(&begun).await, [waiting(2, &goes_with_test)]);
    let whole = planets("one.xml", "two.xml");
    revise(&begun, planets_id, (root, "test.xml"), &whole).await;
    let pinned =
        |version: u32| json!([{ "stimulus": passage_id, "version": version, "title": "Mars" }]);
    let taken = json!(["test", 2, null, [], pinned(2), []]);
    assert_eq!(corrected(&begun).await, [taken]);
    rescore_once(&begun, &json!({ "test_version": 2 }), 1).await;
    assert_eq!(corrected(&begun).await, [json!(null); 0]);

    correct("four moons").await;
    let other = planets("two.xml", "one.xml");
    revise(&begun, planets_id, (root, "test.xml"), &other).await;
    correct("five moons").await;
    let other = json!([{ "kind": "questions", "place": "Planets" }]);
    let expected = [
        waiting(4, &other),
        json!(["test", 3, null, [], pinned(3), other]),
    ];
    assert_eq!(corrected(&begun).await, expected);

    let closed = begun.tenant.client.close_delivery(&begun.delivery, None);
    assert_eq!(closed.await.status, StatusCode::OK);
    assert_eq!(corrected(&begun).await, [json!(null); 0]);
}

/// kernel/results#Question taken out of a section
#[tokio::test]
async fn a_section_that_refers_to_other_questions_is_listed_as_not_taken() {
    let both = item_ref("I1", "one.xml") + &item_ref("I2", "two.xml");
    let set = |title: &str, members: &str| section("set", title, members);
    let files = package(&questions(
        "two moons",
        &[
            (SECTION_TYPE, "set.xml", set("A set", &both)),
            (
                TEST_TYPE,
                "test.xml",
                test("planets", &section_ref("S2", "set.xml")),
            ),
        ],
    ));
    let (begun, import) = started_of(&files).await;
    let root = import["root"].as_str().expect("a root");
    let set_id = id(&import, "sections", 0);
    revise(&begun, set_id, (root, "set.xml"), &set("The set", &both)).await;
    assert_eq!(corrected(&begun).await, [json!(null); 0]);

    let one = item_ref("I1", "one.xml");
    revise(&begun, set_id, (root, "set.xml"), &set("The set", &one)).await;
    let other = json!([{ "kind": "questions" }]);
    let expected = json!(["section", 3, null, null, null, other]);
    assert_eq!(corrected(&begun).await, [expected]);
}
