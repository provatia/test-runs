//! Content found in the item bank: where it is used, the kinds of its
//! questions, and the topic of an item.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::{assembled, imported_items};
use crate::instance::{Instance, PlatformDatabase, SendChecked};
use crate::pass_marks::{package, tryout};
use crate::questions::{create, created};
use crate::rescoring::{Rescored, rescore};
use crate::support::questions_of_each_kind::question;
use crate::support::{
    PreviewAttempt, Unserved, asked_earlier, examination_of, import_package, numbered_package,
    open_window, package_of, publish, signed_in, signed_in_to, within,
};

/// The entries of a page that the assessment platform lists at `path`.
async fn listed(instance: &Instance, session: &str, path: &str) -> Vec<Value> {
    let page = instance.read(path, session).await;
    page["data"].as_array().expect("a page").clone()
}

/// The entries of the list at `path`, read one a page from its first page
/// to its last.
pub(crate) async fn page_by_page(instance: &Instance, session: &str, path: &str) -> Vec<Value> {
    let mut entries = Vec::new();
    let mut query = "?limit=1".to_owned();
    loop {
        let page = instance.read(&format!("{path}{query}"), session).await;
        entries.extend(page["data"].as_array().expect("a page").clone());
        let Some(cursor) = page["next_cursor"].as_str() else {
            return entries;
        };
        query = format!("?limit=1&cursor={cursor}");
    }
}

/// The title of each entry of a page listed at `path`.
async fn titles(instance: &Instance, session: &str, path: &str) -> Vec<String> {
    listed(instance, session, path)
        .await
        .iter()
        .map(|entry| entry["title"].as_str().expect("a title").to_owned())
        .collect()
}

/// platform/item-bank#Question used in an earlier version
/// platform/item-bank#Question used nowhere
#[tokio::test]
async fn a_question_names_the_tests_that_hold_it_and_how_many_examinations_offer_each() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported_items(&instance, &session, &package("A")).await;
    let last = format!("/v1/content/{}/references", items[3]);
    let imported = listed(&instance, &session, &last).await;
    assert_eq!(imported.len(), 1, "the test of the package: {imported:?}");
    let mut planets = tryout(&items);
    planets["title"] = json!("Planets");
    let test = assembled(&instance, &session, &planets).await;
    for _ in 0..2 {
        examination_of(&instance, &session, (&test, 1), &open_window()).await;
    }
    let corrected = import_package(&instance, &session, &package("B")).await;
    assert_eq!(corrected.status(), StatusCode::CREATED);
    let previewed = json!({ "item": items[3], "version": 2 });
    let _open = PreviewAttempt::of(&instance, &session, &previewed).await;

    let referring = listed(&instance, &session, &last).await;

    assert_eq!(referring.len(), 2, "no test of a preview: {referring:?}");
    assert_eq!(
        referring[1],
        json!({
            "id": test["id"],
            "kind": "test",
            "title": "Planets",
            "version": 1,
            "referenced_versions": [1],
            "examinations": 2,
        })
    );
    assert_eq!(referring[0]["examinations"], 0);
    let paged = page_by_page(&instance, &session, &last).await;
    assert_eq!(paged, referring);
    let tests = listed(&instance, &session, "/v1/tests").await;
    let paged = page_by_page(&instance, &session, "/v1/tests").await;
    assert!(tests.len() > 1, "{tests:?}");
    assert_eq!(paged, tests);

    let unused = test["id"].as_str().expect("an identifier");
    let nowhere = format!("/v1/content/{unused}/references");
    assert_eq!(
        listed(&instance, &session, &nowhere).await,
        Vec::<Value>::new()
    );
}

/// A draft of the test is not among them, nor a preview of the question.
///
/// platform/item-bank#Test given the corrected question after an examination
/// platform/item-bank#Test changed after a publication
#[tokio::test]
async fn a_question_names_each_examination_that_holds_it_with_the_version_that_scores_it() {
    let rescored = Rescored::new().await;
    let instance = &rescored.published.instance;
    let administrator = &rescored.administrator;
    let examination = rescored.published.read().await;
    let (question, version) = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let test = json!({ "id": examination["test"], "version": 2 });
    let next = examination_of(instance, administrator, (&test, 1), &open_window()).await;
    publish(instance, administrator, &next)
        .await
        .json_with(StatusCode::OK);
    let opens = instance
        .read(&format!("/v1/examinations/{next}"), administrator)
        .await["opens_at"]
        .clone();
    examination_of(instance, administrator, (&test, 0), &open_window()).await;
    let previewed = json!({ "item": question, "version": 1 });
    let _open = PreviewAttempt::of(instance, administrator, &previewed).await;
    let author = rescored
        .published
        .staff_session("budi@example.org", &[Role::Author])
        .await;
    let path = format!("/v1/content/{question}/examinations");
    let expected = |scored_by: i64, released: u32| {
        let first = rescored.published.examination.as_str();
        [
            json!({ "id": next, "title": "Planets, January", "state": "published",
                    "opens_at": opens, "versions": [2], "annulled": false,
                    "started": 0, "released": 0 }),
            json!({ "id": first, "title": examination["title"], "state": "closed",
                    "opens_at": examination["opens_at"], "versions": [scored_by],
                    "annulled": false, "started": 2, "released": released }),
        ]
    };

    assert_eq!(listed(instance, &author, &path).await, expected(1, 0));
    assert_eq!(
        page_by_page(instance, &author, &path).await,
        expected(1, 0),
        "read one a page"
    );

    let corrected = json!({ "item": question, "version": version, "reason": "Wrong key" });
    rescore(&rescored.published, administrator, &corrected).await;
    let releasing = format!(
        "/v1/examinations/{}/release",
        rescored.published.examination
    );
    let released = instance.post(&releasing, administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    assert_eq!(listed(instance, &author, &path).await, expected(version, 2));

    let test = examination["test"].as_str().expect("an identifier");
    let of_test = format!("/v1/content/{test}/examinations");
    let mut offering = expected(1, 2);
    assert_eq!(
        listed(instance, &author, &of_test).await,
        offering,
        "the question of the first alone was corrected"
    );
    assert_eq!(page_by_page(instance, &author, &of_test).await, offering);
    let corrected = json!({ "test_version": 2, "reason": "Wrong key" });
    rescore(&rescored.published, administrator, &corrected).await;
    offering[1]["versions"] = json!([2]);
    assert_eq!(listed(instance, &author, &of_test).await, offering);

    let none = "/v1/content/tst_01m92px12yf8qvgv88322cfnjs/examinations";
    let missing = instance.get(none, &author).await;
    assert_eq!(
        missing.status(),
        StatusCode::NOT_FOUND,
        "{}",
        missing.text()
    );
}

/// platform/item-bank#Question of a set in a test
#[tokio::test]
async fn a_test_names_the_question_set_through_which_it_holds_a_question() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &package("A")).await;
    let set = json!({ "title": "Ratios", "items": [{ "item": items[3], "version": 1 }] });
    let set = instance
        .post("/v1/question-sets", &session, &set)
        .await
        .json_with(StatusCode::CREATED);
    let moons = json!({ "title": "Moons", "items": [{ "item": items[0] }] });
    let planets = json!({
        "title": "Planets",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Planets", "sections": [moons, { "question_set": set["id"] }] }],
    });
    let test = assembled(&instance, &session, &planets).await;

    let path = format!("/v1/content/{}/references", items[3]);
    let referring = listed(&instance, &session, &path).await;

    let holding = |id: &Value| {
        let found = referring.iter().find(|content| content["id"] == *id);
        found.expect("what holds the question")
    };
    assert_eq!(
        holding(&test["id"])["through"],
        json!([{ "id": set["id"], "title": "Ratios", "referenced_versions": [1] }])
    );
    assert_eq!(holding(&set["id"]).get("through"), None);
}

/// The files of a package of a test of one item, which presents the passage
/// "Mars" as its stimulus `passage`.
pub(crate) fn passage_package() -> Vec<(String, Vec<u8>)> {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbit" title="Orbit" adaptive="false" time-dependent="false">
  <qti-assessment-stimulus-ref identifier="passage" href="passage.xml"/>
  <qti-item-body><p>Read the passage.</p></qti-item-body>
</qti-assessment-item>"#;
    let passage = r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="Mars">
  <qti-stimulus-body><p>Mars orbits the Sun in 687 days.</p></qti-stimulus-body>
</qti-assessment-stimulus>"#;
    let resource = r#"<resource identifier="passage" type="imsqti_stimulus_xmlv3p0" href="passage.xml"><file href="passage.xml"/></resource></resources>"#;
    let mut files = package_of("reading", &[("orbit.xml".to_owned(), item.to_owned())]);
    let (_, manifest) = files.last_mut().expect("the manifest");
    let text = String::from_utf8(manifest.clone()).expect("the manifest is UTF-8");
    *manifest = text.replace("</resources>", resource).into_bytes();
    files.push(("passage.xml".to_owned(), passage.as_bytes().to_vec()));
    files
}

#[tokio::test]
async fn a_passage_names_the_items_that_present_it_and_the_test_that_holds_it() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let files = passage_package();
    let imported = import_package(&instance, &session, &files).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let stimuli = listed(&instance, &session, "/v1/content?kind=stimulus").await;
    let stimulus = stimuli[0]["id"].as_str().expect("an identifier");

    let referring = listed(
        &instance,
        &session,
        &format!("/v1/content/{stimulus}/references"),
    )
    .await;

    let mut held: Vec<(&Value, &Value)> = referring
        .iter()
        .map(|content| (&content["kind"], &content["examinations"]))
        .collect();
    held.sort_by_key(|(kind, _)| kind.as_str());
    assert_eq!(
        held,
        [(&json!("item"), &Value::Null), (&json!("test"), &json!(0)),]
    );
}

/// platform/item-bank#Essays alone
/// platform/item-bank#Imported slider item
/// platform/item-bank#Question in two parts
/// platform/item-bank#Spoken question
/// platform/item-bank#Imported custom interaction
#[tokio::test]
async fn items_are_listed_with_the_kinds_of_their_questions_the_newest_first() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let sample = provatia_service_testing::content::package_files("sample");
    let source = |path: &str| {
        let (_, bytes) = sample
            .iter()
            .find(|(name, _)| name == path)
            .expect("an item of the sample");
        String::from_utf8(bytes.clone()).expect("an item is UTF-8")
    };
    let choice = source("items/choice/max-choices/item.xml");
    let start = choice.find("<qti-choice-interaction").expect("a choice");
    let end = "</qti-choice-interaction>";
    let stop = choice.find(end).expect("a choice ends") + end.len();
    let two_parts = source("items/hottext/single/item.xml")
        .replace("rendering-hottext-single", "two-parts")
        .replace("A year on Mars", "Two parts")
        .replace(
            "<qti-outcome-declaration",
            r#"<qti-response-declaration identifier="SECOND" cardinality="multiple" base-type="identifier"/><qti-outcome-declaration"#,
        )
        .replace(
            "</qti-item-body>",
            &format!(
                "{}</qti-item-body>",
                choice[start..stop].replace(r#""RESPONSE""#, r#""SECOND""#)
            ),
        );
    for files in [
        numbered_package("choices", 1..=3),
        sample.clone(),
        package_of("parts", &[("two-parts.xml".to_owned(), two_parts)]),
        package_of(
            "last",
            &[(
                "slider.xml".to_owned(),
                source("items/slider/step/item.xml")
                    .replace(r#"identifier="rendering-slider""#, r#"identifier="last""#),
            )],
        ),
    ] {
        let imported = import_package(&instance, &session, &files).await;
        assert_eq!(
            imported.status(),
            StatusCode::CREATED,
            "{}",
            imported.text()
        );
    }

    let items = listed(&instance, &session, "/v1/content?kind=item").await;
    let spoken = json!({
        "kind": "spoken",
        "language": "en",
        "text": "<p>Describe the red planet.</p>",
        "prepare_seconds": 15,
        "speak_seconds": 45,
    });
    created(&instance, &session, &spoken).await;
    assert_eq!(items[0]["qti_identifier"], "last");
    assert_eq!(items[0]["question_kinds"], json!(["other"]));
    assert_eq!(items[1]["question_kinds"], json!(["words", "choice"]));
    let media = items
        .iter()
        .find(|item| {
            item["qti_identifier"]
                .as_str()
                .is_some_and(|id| id.contains("media"))
        })
        .expect("the item of a sound");
    assert_eq!(media["question_kinds"], json!([]));
    for (kind, count) in [
        ("choice", 6),
        ("statements", 1),
        ("typed", 1),
        ("essay", 1),
        ("spoken", 1),
        ("gaps", 2),
        ("words", 2),
        ("picture", 6),
        ("other", 8),
    ] {
        let path = format!("/v1/content?question_kind={kind}");
        let found = listed(&instance, &session, &path).await;
        assert_eq!(found.len(), count, "{kind}: {found:?}");
        for item in &found {
            let kinds = item["question_kinds"].as_array().expect("the kinds");
            assert!(kinds.contains(&json!(kind)), "{kind}: {item}");
        }
    }
    let tests = listed(&instance, &session, "/v1/content?kind=test").await;
    assert_eq!(tests[0].get("question_kinds"), None);
}

/// platform/item-bank#Questions of 5 and of 10 points
/// platform/item-bank#Questions chosen last week
#[tokio::test]
async fn questions_are_listed_with_their_points_and_by_their_identifiers() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let without = imported_items(&instance, &session, &passage_package()).await;
    let mut ids = without;
    for points in [5, 10, 3, 1] {
        let written = question("essay", &json!({ "points": points }));
        let key = format!("points-{points}");
        let stored: Value = create(&instance, &session, &written, &key).await.json();
        ids.push(stored["id"].as_str().expect("an identifier").to_owned());
    }
    // The last is not asked for, and so is not listed.
    ids.pop();
    let gone = format!("/v1/content/{}", ids[3]);
    let deleted = instance.delete(&gone, &session).await;
    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );

    let named = format!("/v1/content?ids={}", ids.join(","));
    let found = listed(&instance, &session, &named).await;

    let points: Vec<Value> = found
        .iter()
        .map(|item| json!([item["id"], item.get("points")]))
        .collect();
    assert_eq!(
        points,
        [
            json!([ids[2], 10.0]),
            json!([ids[1], 5.0]),
            json!([ids[0], null])
        ]
    );
    let repeated = |times: usize| vec![ids[0].as_str(); times].join(",");
    let most = format!("/v1/content?ids={}", repeated(100));
    assert_eq!(listed(&instance, &session, &most).await.len(), 1);
    for refused in [
        "itm_moons",
        "att_00000000000000000000000001",
        &repeated(101),
    ] {
        let path = format!("/v1/content?ids={refused}");
        let answer = instance.get(&path, &session).await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(answer.json::<Value>()["errors"][0]["field"], "ids");
    }
}

/// The actions on `content` in the audit trail, in its order.
async fn classified(instance: &Instance, content: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT action FROM audit_records
         WHERE resource = $1 AND action LIKE 'content.classify%' ORDER BY audit_record_id",
    )
    .bind(content)
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit records")
}

/// platform/item-bank#Choice questions of a topic
#[tokio::test]
async fn items_are_found_by_their_topic_and_kind_and_the_topics_in_use_are_listed() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let choices = numbered_package("choices", 1..=5);
    let items = imported_items(&instance, &session, &choices).await;
    let examination = provatia_service_testing::content::package_files("examination");
    imported_items(&instance, &session, &examination).await;
    let essays = listed(&instance, &session, "/v1/content?question_kind=essay").await;
    let essay = essays[0]["id"].as_str().expect("an identifier").to_owned();
    let path = |item: &str| format!("/v1/content/{item}");

    for (item, topic) in [
        (&items[0], "Ratios"),
        (&items[1], " rat\u{200B}ios "),
        (&items[2], "RATIOS"),
        (&items[3], "Percentages"),
        (&essay, "Ratios"),
    ] {
        let change = json!({ "topic": topic });
        let changed = instance.patch(&path(item), &session, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        let changed: Value = changed.json();
        let written = if topic == "Percentages" {
            topic
        } else {
            "Ratios"
        };
        assert_eq!(changed["topic"], written);
        assert_eq!(changed["version"], 1, "a topic makes no version");
    }

    // With a soft hyphen in it, as a page that it was copied from has it.
    let found = "/v1/content?question_kind=choice&topic=ra%C2%ADtios&title=";
    assert_eq!(listed(&instance, &session, found).await.len(), 3);
    let title = titles(&instance, &session, "/v1/content?topic=Percentages").await;
    assert_eq!(title.len(), 1);
    let narrowed = format!(
        "/v1/content?topic=ratios&title={}",
        title[0].replace(' ', "%20")
    );
    assert_eq!(listed(&instance, &session, &narrowed).await.len(), 0);
    let topics = [
        json!({ "topic": "Ratios" }),
        json!({ "topic": "Percentages" }),
    ];
    assert_eq!(listed(&instance, &session, "/v1/topics").await, topics);
    assert_eq!(
        page_by_page(&instance, &session, "/v1/topics").await,
        topics
    );

    let tag = instance.tag_of(&path(&items[3]), &session).await;
    let kept = instance
        .patch(
            &path(&items[3]),
            &session,
            &json!({ "topic": "Percentages" }),
        )
        .await;
    assert_eq!(kept.status(), StatusCode::OK);
    let removed = json!({ "topic": null });
    let removed = instance.patch(&path(&items[3]), &session, &removed).await;
    assert_eq!(removed.json::<Value>().get("topic"), None);
    let late = json!({ "topic": "Shares" });
    let late = instance
        .patch_tagged(&path(&items[3]), &session, tag.as_deref(), &late)
        .await;
    assert_eq!(late.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(
        listed(&instance, &session, "/v1/topics").await,
        [json!({ "topic": "Ratios" })]
    );
    assert_eq!(
        classified(&instance, &items[3]).await,
        ["content.classify", "content.classify"],
        "the change that kept the topic, and the refused one, leave none"
    );
}

#[tokio::test]
async fn a_topic_is_refused_out_of_its_bounds_and_for_what_is_no_item() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &numbered_package("one", 1..=1)).await;
    let tests = listed(&instance, &session, "/v1/content?kind=test").await;
    let test = tests[0]["id"].as_str().expect("an identifier");
    let longest = json!({ "topic": "a".repeat(100) });
    let path = format!("/v1/content/{}", items[0]);
    let taken = instance.patch(&path, &session, &longest).await;
    assert_eq!(taken.status(), StatusCode::OK, "{}", taken.text());
    let long = "a".repeat(101);
    for (content, topic) in [
        (items[0].as_str(), json!("  ")),
        (items[0].as_str(), json!(long)),
        (items[0].as_str(), json!("a\nb")),
        (items[0].as_str(), json!(3)),
        (test, json!("Ratios")),
    ] {
        let path = format!("/v1/content/{content}");
        let change = json!({ "topic": topic });
        let refused = instance.patch(&path, &session, &change).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let refused: Value = refused.json();
        assert_eq!(refused["errors"][0]["field"], "/topic", "{refused}");
    }
}

/// A change of a topic whose record cannot be written has reached the kernel,
/// so the audit trail says that it was asked for.
#[tokio::test]
async fn a_change_of_a_topic_whose_outcome_was_lost_is_recorded_as_asked() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &numbered_package("one", 1..=1)).await;
    let path = format!("/v1/content/{}", items[0]);
    instance
        .database
        .fail_commits_writing("audit_records")
        .await;
    let change = json!({ "topic": "Ratios" });
    let failed = instance.patch(&path, &session, &change).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    instance
        .database
        .allow_commits_writing("audit_records")
        .await;
    asked_earlier(&instance, 2).await;
    within(Duration::from_secs(60), || async {
        classified(&instance, &items[0]).await == ["content.classify_unconfirmed"]
    })
    .await;
}

/// The list of content, its narrowed forms, and where an item is used cost the
/// same for one item in one test as for 30 items in 30 tests.
#[tokio::test]
async fn finding_content_sends_the_same_for_one_test_as_for_thirty() {
    let mut sent = Vec::new();
    for tests in [1, 30] {
        let proxy = RecordingProxy::start().await;
        let database = PlatformDatabase::create_logged().await;
        let unserved = Unserved::on(database, proxy.url().as_str());
        let (instance, session, _) = signed_in_to(unserved, &[Role::Author]).await;
        let items = imported_items(&instance, &session, &numbered_package("many", 1..=tests)).await;
        for number in 1..tests {
            let title = format!("Test {number}");
            let assembly = json!({
                "title": title,
                "navigation_mode": "nonlinear",
                "parts": [{
                    "title": "Part",
                    "sections": [{ "title": "Section", "items": [{ "item": items[0] }] }],
                }],
            });
            assembled(&instance, &session, &assembly).await;
        }
        let topic = json!({ "topic": "Ratios" });
        let changed = instance
            .patch(&format!("/v1/content/{}", items[0]), &session, &topic)
            .await;
        assert_eq!(changed.status(), StatusCode::OK);
        for path in [
            "/v1/content?limit=100".to_owned(),
            "/v1/content?question_kind=choice&topic=Ratios".to_owned(),
            "/v1/topics".to_owned(),
            format!("/v1/content/{}/references", items[0]),
        ] {
            let before = proxy.recorded().len();
            let request = instance.with_session(Method::GET, &path, &session);
            let (answer, statements) = instance.database.count_of(request.send_checked()).await;
            assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
            let requests = proxy.recorded()[before..]
                .iter()
                .filter(|request| request.path != "/v1/events")
                .count();
            if path.ends_with("references") {
                let referring: Value = answer.json();
                let count = referring["data"].as_array().map(Vec::len);
                assert_eq!(count, usize::try_from(tests).ok());
            }
            sent.push((statements, requests));
        }
    }
    assert_eq!(sent[..4], sent[4..]);
    assert_eq!(sent[..4], [(7, 1), (7, 1), (7, 1), (10, 1)]);
}
