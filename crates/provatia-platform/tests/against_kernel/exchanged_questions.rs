//! Questions exchanged of an imported test, and of one from a template: the
//! next version, which differs in the places named alone, what an exchange
//! refuses, and the tests whose questions cannot be exchanged.

use provatia_kernel_client::{ContentId, ItemToPlace, SectionToPlace, TestId};
use provatia_kernel_testing::IssuedCredential;
use provatia_platform::access::Role;
use provatia_test_cat_engine::TestCatEngine;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::assembled;
use crate::finding_content::passage_package;
use crate::instance::{Answer, Instance, SendChecked};
use crate::pass_marks::scored_package;
use crate::passages::rivers;
use crate::questions::{created, recorded};
use crate::support::questions_of_each_kind::question;
use crate::support::{
    PreviewAttempt, Published, Unserved, adaptive_package, import_package, kernel, open_window,
    signed_in, taken_attempt, with_test_parts,
};
use crate::tests_from_templates::{filled, made, multiply};

/// The files of a package of five items: the first three in the places `I1`,
/// `I2`, and `I3` of its test, and two in none. `Question 2`, in `I3`,
/// declares no maximum of its score, `Question 4` one of 2 points, and each
/// of the others one of 1. The first place has a weight and a time of its
/// own, and `within` stands before it.
pub(crate) fn package(within: &str) -> Vec<(String, Vec<u8>)> {
    let part = format!(
        r#"<qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Questions" visible="true">{within}
      <qti-assessment-item-ref identifier="I1" href='items/q0.xml' category="easy">
        <qti-time-limits max-time="60"/>
        <qti-weight identifier="DOUBLE" value="2"/>
      </qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I2" href="items/q1.xml"/>
      <qti-assessment-item-ref identifier="I3" href="./items/q2.xml"/>
    </qti-assessment-section>
  </qti-test-part>"#
    );
    let items = [(1, "A"), (1, "A"), (1, "A"), (1, "A"), (2, "A")];
    let mut files = with_test_parts(&scored_package(&items), &part);
    let (_, third) = files
        .iter_mut()
        .find(|(path, _)| path == "items/q2.xml")
        .expect("the third item");
    let text = String::from_utf8(third.clone()).expect("the item is UTF-8");
    *third = text.replace(r#" normal-maximum="1""#, "").into_bytes();
    files
}

/// The files of [`package`], whose section shows the picture `orbits.png`, the
/// last of the files, in its instructions.
pub(crate) fn pictured_package() -> Vec<(String, Vec<u8>)> {
    let picture = r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body><p><img src="orbits.png" alt="Orbits"/></p></qti-content-body></qti-rubric-block>"#;
    let mut pictured = package(picture);
    for (path, bytes) in &mut pictured {
        if path == "imsmanifest.xml" {
            let listed = r#"<file href="test.xml"/><file href="orbits.png"/>"#;
            let manifest = String::from_utf8(bytes.clone()).expect("the manifest is UTF-8");
            *bytes = manifest
                .replace(r#"<file href="test.xml"/>"#, listed)
                .into_bytes();
        }
    }
    let drawn = provatia_service_testing::content::files()
        .into_iter()
        .find(|(path, _)| path.starts_with("images/"));
    let (_, drawn) = drawn.expect("the planets have a picture");
    pictured.push(("orbits.png".to_owned(), drawn));
    pictured
}

/// The identifier of the item whose title is `title`.
async fn item(instance: &Instance, session: &str, title: &str) -> Value {
    let listed = instance.read("/v1/content?kind=item", session).await;
    let items = listed["data"].as_array().expect("a page");
    let titled = items.iter().find(|item| item["title"] == title);
    titled.expect("an item of the title")["id"].clone()
}

/// The test of [`package`], imported with `session`.
pub(crate) async fn imported(
    instance: &Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
) -> String {
    let answer = import_package(instance, session, files).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    let imported: Value = answer.json();
    let content = imported["content"].as_array().expect("the content");
    let test = content.iter().find(|content| content["kind"] == "test");
    let id = &test.expect("a test")["id"];
    id.as_str().expect("an identifier").to_owned()
}

/// The answer to a request with `session` to exchange `questions` in version
/// `version` of `test`, under the idempotency key `key`.
pub(crate) async fn exchange(
    instance: &Instance,
    session: &str,
    (test, version): (&str, u32),
    questions: &Value,
    key: &str,
) -> Answer {
    let stated = json!({ "version": version, "questions": questions });
    exchange_stating(instance, session, test, &stated, key).await
}

/// The answer to the exchange in `test` that `stated` asks for.
async fn exchange_stating(
    instance: &Instance,
    session: &str,
    test: &str,
    stated: &Value,
    key: &str,
) -> Answer {
    let path = format!("/v1/tests/{test}/question-exchanges");
    instance
        .with_session(Method::POST, &path, session)
        .header("idempotency-key", key)
        .json(stated)
        .send_checked()
        .await
}

/// The questions of `test`, as `session` reads them.
async fn questions(instance: &Instance, session: &str, test: &str) -> Value {
    instance
        .read(&format!("/v1/tests/{test}/questions"), session)
        .await
}

/// The version of `test` and the title in each of its places.
async fn titles(instance: &Instance, session: &str, test: &str) -> (Value, Vec<String>) {
    let held = questions(instance, session, test).await;
    let titles = held["parts"][0]["sections"][0]["questions"]
        .as_array()
        .expect("the questions")
        .iter()
        .map(|question| question["title"].as_str().expect("a title").to_owned());
    (held["version"].clone(), titles.collect())
}

/// The document of version `version` of `test`, as `session` reads it,
/// without the value of each `href`.
async fn without_paths(
    instance: &Instance,
    session: &str,
    (test, version): (&str, u32),
) -> Vec<String> {
    let path = format!("/v1/content/{test}/versions/{version}");
    let read = instance.with_session(Method::GET, &path, session);
    let document = read.send_checked().await.text().to_owned();
    let mut parts = document.split(" href=");
    let first = parts.next().expect("a document").to_owned();
    let after = |text: &str| {
        let (quote, value) = text.split_at(1);
        let (_, rest) = value.split_once(quote).expect("the value ends");
        rest.to_owned()
    };
    std::iter::once(first).chain(parts.map(after)).collect()
}

/// The code of a refusal, and the fields it names.
fn refusal(answer: &Answer) -> (StatusCode, Value, Vec<Value>) {
    let problem: Value = answer.json();
    let errors = problem["errors"].as_array().into_iter().flatten();
    (
        answer.status(),
        problem["code"].clone(),
        errors.map(|error| error["field"].clone()).collect(),
    )
}

/// platform/item-bank#First question of a section exchanged
/// platform/item-bank#Question exchanged for another
#[tokio::test]
async fn a_question_exchanged_stands_in_the_next_version_and_not_in_an_open_examination() {
    let kernel_url = provatia_kernel_testing::kernel_url();
    let published = Published::as_staff(
        Unserved::new(kernel_url.as_str()).await,
        (&package(""), 1),
        &open_window(),
        &Role::ALL,
    )
    .await;
    let (instance, session) = (&published.instance, published.session.as_str());
    let test = published.read().await["test"].clone();
    let id = test.as_str().expect("an identifier");
    let new = item(instance, session, "Question 3").await;

    let first = json!([{ "place": "I1", "item": new }]);
    let exchanged = exchange(instance, session, (id, 1), &first, "first").await;

    assert_eq!(
        exchanged.status(),
        StatusCode::CREATED,
        "{}",
        exchanged.text()
    );
    let second = format!("{id}/versions/2");
    assert_eq!(
        exchanged.headers()["location"],
        format!("/v1/content/{second}")
    );
    let exchanged: Value = exchanged.json();
    assert_eq!(
        (
            &exchanged["id"],
            &exchanged["version"],
            &exchanged["unchecked_places"]
        ),
        (&test, &json!(2), &json!([]))
    );
    let before = ["q0", "q1", "q2"];
    let after = ["q3", "q1", "q2"];
    let previewed = PreviewAttempt::start(instance, session, &json!({ "id": test }), 2).await;
    assert_eq!(previewed.item_identifiers().await, after);
    let entered = published.enter(published.entry()).await;
    published.admit(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entered).await;
    let presented = PreviewAttempt { attempt, token };
    assert_eq!(
        presented.item_identifiers().await,
        before,
        "the open examination"
    );
    let documents =
        [1, 2].map(async |version| without_paths(instance, session, (id, version)).await);
    let [first, next] = documents;
    assert_eq!(
        first.await,
        next.await,
        "nothing but the references changed"
    );
    let before = item(instance, session, "Question 0").await;
    let holding = async |question: &Value| {
        let question = question.as_str().expect("an identifier");
        let path = format!("/v1/content/{question}/examinations");
        let listed = instance.read(&path, session).await;
        let listed = listed["data"].as_array().expect("a page").clone();
        let ids = listed.iter().map(|examination| examination["id"].clone());
        ids.collect::<Vec<_>>()
    };
    assert_eq!(holding(&before).await, [json!(published.examination)]);
    assert_eq!(holding(&new).await, Vec::<Value>::new());
    let records = recorded(instance, session).await;
    assert_eq!(records, [("content.write".to_owned(), second)]);
    let events = instance.read("/v1/events", session).await;
    let events = events["data"].as_array().expect("the events").iter();
    let last = events
        .rev()
        .find(|event| event["type"] == "content.versioned")
        .expect("the event of the version");
    assert_eq!(last["resource"], test);
    assert_eq!(
        last["state"],
        json!({ "kind": "test", "qti_identifier": "points", "version": 2 })
    );
}

/// platform/item-bank#Two authors at once
#[tokio::test]
async fn of_two_exchanges_in_one_version_the_later_is_refused_and_changes_nothing() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let test = imported(&instance, &session, &package("")).await;
    let new = item(&instance, &session, "Question 3").await;
    let stated = |place: &str| json!([{ "place": place, "item": new }]);

    let first = exchange(&instance, &session, (&test, 1), &stated("I1"), "one").await;
    let later = exchange(&instance, &session, (&test, 1), &stated("I2"), "two").await;

    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    let changed = (StatusCode::CONFLICT, json!("test_changed"), Vec::new());
    assert_eq!(refusal(&later), changed);
    let held = ["Question 3", "Question 1", "Question 2"].map(str::to_owned);
    assert_eq!(
        titles(&instance, &session, &test).await,
        (json!(2), held.to_vec())
    );

    let (one, two) = (stated("I2"), stated("I3"));
    let (one, two) = tokio::join!(
        exchange(&instance, &session, (&test, 2), &one, "three"),
        exchange(&instance, &session, (&test, 2), &two, "four"),
    );
    let refused = if one.status() == StatusCode::CREATED {
        two
    } else {
        one
    };
    assert_eq!(refusal(&refused), changed, "at once");
    assert_eq!(titles(&instance, &session, &test).await.0, 3);
}

/// platform/item-bank#Two points for one
/// platform/item-bank#Wrong answer that begins to cost
/// platform/item-bank#New question that does not show what an answer gives
/// platform/item-bank#Imported question without a maximum
#[tokio::test]
async fn an_exchanged_question_gives_the_points_of_the_one_before_where_these_are_known() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let mut files = package("");
    multiply(&mut files, "items/q3.xml");
    let test = imported(&instance, &session, &files).await;
    let unshown = item(&instance, &session, "Question 3").await;
    let two_points = item(&instance, &session, "Question 4").await;
    let without = item(&instance, &session, "Question 2").await;
    let options = ["A", "B"].map(|id| json!({ "id": id, "text": id }));
    let costing = json!({ "options": options, "right": "A", "wrong_costs": 1 });
    let costing = created(&instance, &session, &question("one_answer", &costing)).await;

    let begins = json!([{ "place": "I1", "item": costing["id"] }]);
    let refused = exchange(&instance, &session, (&test, 1), &begins, "costs").await;
    assert_eq!(refusal(&refused).2, [json!("/questions/0/item")]);
    let told = "gives -1 to 1 points for one answer, and the question in its place gives 0 to 1";
    assert!(refused.text().contains(told), "{}", refused.text());
    let other_points = json!([
        { "place": "I3", "item": two_points },
        { "place": "I2", "item": two_points },
        { "place": "I1", "item": without },
    ]);
    let refused = exchange(&instance, &session, (&test, 1), &other_points, "points").await;
    let named = vec![json!("/questions/1/item"), json!("/questions/2/item")];
    assert_eq!(
        refusal(&refused),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_request"),
            named
        )
    );
    assert_eq!(titles(&instance, &session, &test).await.0, 1);

    let third = json!([
        { "place": "I3", "item": two_points },
        { "place": "I2", "item": unshown },
    ]);
    for repeated in [false, true] {
        let exchanged = exchange(&instance, &session, (&test, 1), &third, "third").await;
        let status = exchanged.status();
        assert_eq!(status, StatusCode::CREATED, "{}", exchanged.text());
        let exchanged: Value = exchanged.json();
        assert_eq!(exchanged["version"], 2, "{repeated}");
        let unchecked = json!(["I3", "I2"]);
        assert_eq!(exchanged["unchecked_places"], unchecked, "{repeated}");
    }
}

/// The version of an exchange stays its answer once a colleague has exchanged
/// another question.
#[tokio::test]
async fn an_exchange_repeated_after_a_colleagues_is_answered_with_its_own_version() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let test = imported(&instance, &session, &package("")).await;
    let new = item(&instance, &session, "Question 3").await;
    for (place, version, key) in [
        ("I1", 1, "first"),
        ("I2", 2, "colleague"),
        ("I1", 1, "first"),
    ] {
        let stated = json!([{ "place": place, "item": new }]);
        let answer = exchange(&instance, &session, (&test, version), &stated, key).await;
        let exchanged: Value = answer.json_with(StatusCode::CREATED);
        assert_eq!(exchanged["version"], version + 1, "{key}");
    }
}

/// An exchange that failed as it was recorded, repeated, is the version that
/// the kernel stored first, though another request began from it meanwhile.
#[tokio::test]
async fn an_exchange_that_was_cut_off_is_ended_by_its_repeat() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let test = imported(&instance, &session, &package("")).await;
    let new = item(&instance, &session, "Question 3").await;
    let first = json!([{ "place": "I1", "item": new }]);
    let database = &instance.database;
    let unconfirmed = async || -> Vec<Value> {
        sqlx::query_scalar("SELECT to_jsonb(kept) FROM unconfirmed_records kept")
            .fetch_all(&database.pool)
            .await
            .expect("the records")
    };

    database.fail_commits_writing("audit_records").await;
    let failed = exchange(&instance, &session, (&test, 1), &first, "first").await;
    database.allow_commits_writing("audit_records").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let kept = unconfirmed().await;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].to_string().contains("content.write_unconfirmed"));
    assert!(kept[0].to_string().contains(&test), "{}", kept[0]);

    let other = exchange(&instance, &session, (&test, 1), &first, "other").await;
    assert_eq!(refusal(&other).1, "test_changed");
    let written = format!("{test}/versions/2");
    for sent in ["after the failure", "after its end"] {
        let repeated = exchange(&instance, &session, (&test, 1), &first, "first").await;
        assert_eq!(
            repeated.status(),
            StatusCode::CREATED,
            "{sent}: {}",
            repeated.text()
        );
        assert_eq!(repeated.json::<Value>()["version"], 2, "{sent}");
        assert_eq!(unconfirmed().await, Vec::<Value>::new(), "{sent}");
        let records = recorded(&instance, &session).await;
        assert_eq!(
            records,
            [("content.write".to_owned(), written.clone())],
            "{sent}"
        );
    }
}

/// A test that refers to the set of `Question 0` and `Question 1` after a
/// section of `Question 3` and `Question 2`, held as a document alone, as
/// one made from a template is. The set and `Question 2` have a later version,
/// the set's of one item.
async fn with_question_set(
    instance: &Instance,
    session: &str,
    credential: &IssuedCredential,
) -> String {
    imported(instance, session, &package("")).await;
    let titled = async |title: &str| item(instance, session, title).await;
    let first = json!({ "item": titled("Question 0").await });
    let second = json!({ "item": titled("Question 1").await });
    let store = async |path: &str, items: Value| {
        let stated = json!({ "title": "Ratios", "shuffle": false, "items": items });
        let stored = instance
            .post(path, session, &stated)
            .await
            .json_with(StatusCode::CREATED);
        stored["id"].as_str().expect("an identifier").to_owned()
    };
    let set = store("/v1/question-sets", json!([first, second])).await;

    let kernel = kernel(credential);
    let alone = [titled("Question 3").await, titled("Question 2").await];
    let items = alone.map(|item| ItemToPlace {
        item: item.as_str().expect("an identifier").to_owned().into(),
        version: None,
    });
    let sets = [SectionToPlace {
        section: set.clone().into(),
        version: None,
    }];
    let root = kernel.create_root(&items, &sets, "root").await;
    let root = root.expect("a root");
    let document = format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="ratios" title="Ratios">
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Alone" visible="true">
      <qti-assessment-item-ref identifier="I1" href="../{}"/>
      <qti-assessment-item-ref identifier="I2" href="../{}"/>
    </qti-assessment-section>
    <qti-assessment-section-ref identifier="SET" href="../{}"/>
  </qti-test-part>
</qti-assessment-test>"#,
        root.items[0].path, root.items[1].path, root.sections[0].path,
    );
    let path = "tests/ratios.xml";
    let test = kernel.create_content::<TestId>((&root.id, path), document, "test");
    let test = test.await;
    store(&format!("/v1/question-sets/{set}/versions"), json!([first])).await;
    let mut files = package("").into_iter();
    let same = files.find(|(path, _)| path == "items/q2.xml");
    let (_, same) = same.expect("the third item");
    let same = String::from_utf8(same).expect("the item is UTF-8");
    let next = (&items[1].item, None);
    let next = kernel.create_content_version(next, (&root.id, "same.xml"), same, "same");
    next.await.expect("the later version is stored");
    test.expect("a test").id.to_string()
}

/// The title of each question of `section`, its points, and whether it can
/// be exchanged.
fn told(section: &Value) -> Vec<Value> {
    let questions = section["questions"].as_array().expect("the questions");
    let told = questions.iter().map(|question| {
        assert_eq!(question["question_kinds"], json!(["choice"]));
        assert_eq!(question["version"], 1);
        json!([
            question["title"],
            question["points"],
            question["exchangeable"]
        ])
    });
    told.collect()
}

/// platform/item-bank#Question set among the questions
/// platform/item-bank#Question of a question set
#[tokio::test]
async fn a_question_set_stands_whole_in_its_version_beside_what_is_exchanged() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let test = with_question_set(&instance, &session, &credential).await;
    let new = item(&instance, &session, "Question 0").await;
    let set = [
        json!(["Question 0", 1.0, false]),
        json!(["Question 1", 1.0, false]),
    ];

    let read = questions(&instance, &session, &test).await;
    let sections = &read["parts"][0]["sections"];
    let alone = [
        json!(["Question 3", 1.0, true]),
        json!(["Question 2", null, true]),
    ];
    assert_eq!(told(&sections[0]), alone);
    assert_eq!(told(&sections[1]), set);

    let in_set = json!([{ "place": sections[1]["questions"][0]["place"], "item": new }]);
    let refused = exchange(&instance, &session, (&test, 1), &in_set, "set").await;
    let named = vec![json!("/questions/0/place")];
    assert_eq!(refusal(&refused).2, named, "{}", refused.text());

    let first = json!([{ "place": "I1", "item": new }]);
    let exchanged = exchange(&instance, &session, (&test, 1), &first, "first").await;
    let status = exchanged.status();
    assert_eq!(status, StatusCode::CREATED, "{}", exchanged.text());
    let read = questions(&instance, &session, &test).await;
    let sections = &read["parts"][0]["sections"];
    let [_, second] = alone;
    let exchanged = [json!(["Question 0", 1.0, true]), second];
    assert_eq!(told(&sections[0]), exchanged, "each in its first version");
    assert_eq!(told(&sections[1]), set, "the set in its first version");
}

/// platform/item-bank#Question set of a test made from a template
/// platform/item-bank#Question set that gives other points
#[tokio::test]
async fn a_question_set_is_taken_in_the_version_named_where_that_gives_the_same_points() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let test = with_question_set(&instance, &session, &credential).await;
    let read = questions(&instance, &session, &test).await;
    let superseded = read["superseded_content"].as_array().expect("a list");
    let kinds: Vec<&Value> = superseded.iter().map(|content| &content["kind"]).collect();
    assert_eq!(kinds, ["item", "section"], "{read}");
    let set = &superseded[1]["id"];
    let naming = |set: &Value, version: u32| json!({ "question_set": set, "version": version });
    let take = async |sets: Value, key: &str| {
        let stated = json!({ "version": 1, "questions": [], "question_sets": sets });
        exchange_stating(&instance, &session, &test, &stated, key).await
    };

    let fewer = take(json!([naming(set, 2)]), "fewer").await;
    let named = vec![json!("/question_sets/0/version")];
    assert_eq!(refusal(&fewer).2, named, "{}", fewer.text());
    let told = "gives 1 points, and the version that the test holds gives 2";
    assert!(fewer.text().contains(told), "{}", fewer.text());
    let other = json!("sec_00000000000000000000000001");
    let wrong = json!([naming(set, 1), naming(set, 1), naming(&other, 1)]);
    let wrong = take(wrong, "wrong").await;
    let named = [1, 2].map(|at| json!(format!("/question_sets/{at}/question_set")));
    assert_eq!(refusal(&wrong).2, named, "{}", wrong.text());

    let mut corrected = package("");
    let first = corrected
        .iter_mut()
        .find(|(path, _)| path == "items/q0.xml");
    let (_, first) = first.expect("the first item");
    let document = String::from_utf8(first.clone()).expect("the item is UTF-8");
    let key = |answer: &str| format!("<qti-value>{answer}</qti-value>");
    *first = document.replace(&key("A"), &key("B")).into_bytes();
    imported(&instance, &session, &corrected).await;
    let mut items = Vec::new();
    for title in ["Question 0", "Question 1"] {
        items.push(json!({ "item": item(&instance, &session, title).await }));
    }
    let set_of = set.as_str().expect("an identifier");
    let path = format!("/v1/question-sets/{set_of}/versions");
    let stated = json!({ "title": "Ratios", "shuffle": false, "items": items });
    let stored = instance.post(&path, &session, &stated).await;
    assert_eq!(stored.json_with(StatusCode::CREATED)["version"], 3);
    let taken = take(json!([naming(set, 3)]), "taken").await;
    assert_eq!(taken.json_with(StatusCode::CREATED)["version"], 2);

    let read = questions(&instance, &session, &test).await;
    let held = &read["parts"][0]["sections"][1]["questions"];
    let versions = [0, 1].map(|at| json!([held[at]["title"], held[at]["version"]]));
    let expected = [json!(["Question 0", 2]), json!(["Question 1", 1])];
    assert_eq!(versions, expected);
    let superseded = read["superseded_content"].as_array().expect("a list");
    let kinds: Vec<&Value> = superseded.iter().map(|content| &content["kind"]).collect();
    assert_eq!(kinds, ["item"], "{read}");
}

/// platform/item-bank#Passage of an imported test corrected
#[tokio::test]
async fn an_exchange_of_no_question_takes_a_corrected_passage_and_nothing_else() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let test = imported(&instance, &session, &passage_package()).await;
    let none = json!([]);
    let refused = exchange(&instance, &session, (&test, 1), &none, "early").await;
    let nothing = (
        StatusCode::UNPROCESSABLE_ENTITY,
        json!("invalid_request"),
        vec![json!("/questions")],
    );
    assert_eq!(refusal(&refused), nothing);

    let listed = instance.read("/v1/content?kind=stimulus", &session).await;
    let passage = listed["data"][0]["id"].as_str().expect("an identifier");
    let mut corrected = rivers("Mars orbits the Sun in 686.98 days.");
    corrected["version"] = json!(1);
    let path = format!("/v1/passages/{passage}/versions");
    let stored = instance.post(&path, &session, &corrected).await;
    stored.json_with(StatusCode::CREATED);
    let taken = exchange(&instance, &session, (&test, 1), &none, "passage").await;
    let taken: Value = taken.json_with(StatusCode::CREATED);
    assert_eq!(taken["version"], 2);
    let again = exchange(&instance, &session, (&test, 2), &none, "again").await;
    assert_eq!(refusal(&again), nothing);

    let documents =
        [1, 2].map(async |version| without_paths(&instance, &session, (&test, version)).await);
    let [first, next] = documents;
    assert_eq!(first.await, next.await);
    for (version, days) in [(1, "687 days"), (2, "686.98 days")] {
        let previewed = PreviewAttempt::start(&instance, &session, &taken, version).await;
        let shown = previewed.item().await.to_string();
        assert!(shown.contains(days), "{version}: {shown}");
    }
}

#[tokio::test]
async fn an_exchange_that_names_a_place_or_a_question_wrongly_is_refused_naming_each() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let test = imported(&instance, &session, &package("")).await;
    let new = item(&instance, &session, "Question 3").await;

    let places = json!([
        { "place": "I2", "item": new },
        { "place": "I2", "item": new },
        { "place": "I9", "item": new },
    ]);
    let refused = exchange(&instance, &session, (&test, 1), &places, "places").await;
    let named = ["/questions/1/place", "/questions/2/place"].map(Value::from);
    assert_eq!(refusal(&refused).2, named, "{}", refused.text());
    let lacked = json!([
        { "place": "I2", "item": "itm_00000000000000000000000001" },
        { "place": "I1", "item": new, "version": 9 },
    ]);
    let refused = exchange(&instance, &session, (&test, 1), &lacked, "lacked").await;
    let named = ["/questions/0/item", "/questions/1/item"].map(Value::from);
    assert_eq!(refusal(&refused).2, named, "{}", refused.text());
}

/// platform/test-templates#Third question exchanged
#[tokio::test]
async fn a_test_of_a_template_takes_another_question_in_one_place_and_stays_of_it() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    imported(&instance, &session, &package("")).await;
    let old = item(&instance, &session, "Question 0").await;
    let new = item(&instance, &session, "Question 3").await;
    let template = "upper-secondary-anthropology";
    let stated = filled(template, old.as_str().expect("an identifier"));
    let test = made(&instance, &session, template, &stated).await;
    let id = test["id"].as_str().expect("an identifier");
    let held = questions(&instance, &session, id).await;
    let third = &held["parts"][0]["sections"][0]["questions"][2]["place"];

    let third = json!([{ "place": third, "item": new }]);
    let exchanged = exchange(&instance, &session, (id, 1), &third, "third").await;

    assert_eq!(
        exchanged.status(),
        StatusCode::CREATED,
        "{}",
        exchanged.text()
    );
    assert_eq!(exchanged.json::<Value>()["template"], template);
    let mut expected = vec!["Question 0"; 25];
    expected[2] = "Question 3";
    let (version, titles) = titles(&instance, &session, id).await;
    assert_eq!(version, 2);
    assert_eq!(titles, expected);
    let documents =
        [1, 2].map(async |version| without_paths(&instance, &session, (id, version)).await);
    let [first, next] = documents;
    assert_eq!(first.await, next.await);
}

/// platform/item-bank#Adaptive test
#[tokio::test]
async fn a_test_whose_next_version_would_lack_what_it_uses_is_refused_and_so_is_an_assembled_one() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let engine = TestCatEngine::start().await;
    let adaptive = imported(&instance, &session, &adaptive_package(&engine)).await;
    let pictured = imported(&instance, &session, &pictured_package()).await;
    let new = item(&instance, &session, "Question 3").await;
    let assembly = json!({
        "title": "Planets",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "Planets",
            "sections": [{ "title": "Planets", "items": [{ "item": new }] }],
        }],
    });
    let assembled = assembled(&instance, &session, &assembly).await;
    let assembled = assembled["id"].as_str().expect("an identifier").to_owned();

    let mut refused = vec![
        (adaptive, "questions_not_exchangeable"),
        (pictured, "questions_not_exchangeable"),
        (assembled, "test_assembled"),
    ];
    refused.push((
        with_section_of_a_package(&credential).await,
        "questions_not_exchangeable",
    ));
    for (test, code) in refused {
        let expected = (StatusCode::CONFLICT, json!(code), Vec::new());
        let path = format!("/v1/tests/{test}/questions");
        let read = instance.with_session(Method::GET, &path, &session);
        assert_eq!(refusal(&read.send_checked().await), expected);
        let first = json!([{ "place": "I1", "item": new }]);
        let answer = exchange(&instance, &session, (&test, 1), &first, &test).await;
        assert_eq!(refusal(&answer), expected);
        let content = format!("/v1/content/{test}");
        assert_eq!(instance.read(&content, &session).await["version"], 1);
    }
}

/// A test that refers to a section which no request to the platform wrote, as
/// one that its package brought.
async fn with_section_of_a_package(credential: &IssuedCredential) -> String {
    const QTI: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0""#;
    let kernel = kernel(credential);
    let root = kernel.create_root(&[], &[], "brought").await;
    let root = root.expect("a root").id;
    let item = format!(
        r#"<qti-assessment-item {QTI} identifier="brought" title="Brought" adaptive="false" time-dependent="false"><qti-item-body><p>Mars</p></qti-item-body></qti-assessment-item>"#
    );
    let section = format!(
        r#"<qti-assessment-section {QTI} identifier="SECTION" title="Brought" visible="true"><qti-assessment-item-ref identifier="I1" href="item.xml"/></qti-assessment-section>"#
    );
    for (path, document) in [("item.xml", item), ("section.xml", section)] {
        let stored = kernel.create_content::<ContentId>((&root, path), document, path);
        stored.await.expect("the document is stored");
    }
    let test = format!(
        r#"<qti-assessment-test {QTI} identifier="brought" title="Brought"><qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual"><qti-assessment-section-ref identifier="S" href="section.xml"/></qti-test-part></qti-assessment-test>"#
    );
    let test = kernel.create_content::<TestId>((&root, "test.xml"), test, "test");
    test.await.expect("a test").id.to_string()
}
