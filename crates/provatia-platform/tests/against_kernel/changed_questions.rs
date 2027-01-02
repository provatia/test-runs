//! Questions changed: a version after the latest, whichever version it
//! changes, that an examination under way does not present and a rescoring
//! may take; imported items changed as questions; and those that hold more
//! than a question does, which stay as they are.

use std::time::Duration;

use provatia_kernel_client::ItemId;
use provatia_kernel_testing::{IssuedCredential, send_as_candidate};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Answer, Instance, SendChecked};
use crate::kinds_of_question::{examined, stored};
use crate::pass_marks::take;
use crate::passages::{rivers, test_of_questions};
use crate::question_files::{MARS, place, store};
use crate::questions::{created, recorded, red_planet, test_of};
use crate::rescoring::rescore;
use crate::support::{
    PreviewAttempt, Published, examination_of, import_package, open_window, package_of, publish,
    signed_in, taken_attempt, within,
};

/// The answer to a request with `session` to store `question` as a change
/// of version `version` of `item`, under the idempotency key `key`.
pub(crate) async fn change(
    instance: &Instance,
    session: &str,
    (item, version): (&Value, u32),
    question: &Value,
    key: &str,
) -> Answer {
    let mut body = question.clone();
    body["version"] = json!(version);
    let item = item.as_str().expect("an identifier");
    instance
        .with_session(
            Method::POST,
            &format!("/v1/questions/{item}/versions"),
            session,
        )
        .header("idempotency-key", key)
        .json(&body)
        .send_checked()
        .await
}

/// The red planet question with the text `text`.
fn worded(text: &str) -> Value {
    let mut question = red_planet();
    question["text"] = json!(format!("<p>{text}</p>"));
    question
}

/// Version `version` of the question `item`, as `session` reads it.
async fn version(instance: &Instance, session: &str, item: &Value, version: u32) -> Value {
    let item = item.as_str().expect("an identifier");
    let path = format!("/v1/questions/{item}?version={version}");
    instance.read(&path, session).await
}

/// platform/questions#Two authors at once
/// platform/audit#Question written and corrected
#[tokio::test]
async fn two_changes_of_one_version_are_two_versions_each_recorded_with_its_author() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let other = instance
        .staff_session(organization.into(), "budi@example.org", &[Role::Author])
        .await;
    let first = created(&instance, &session, &red_planet()).await;
    let item = &first["id"];

    for (author, text, number) in [(&other, "Which one?", 2), (&session, "Which is red?", 3)] {
        let changed = change(
            &instance,
            author,
            (item, 1),
            &worded(text),
            &format!("change-{number}"),
        )
        .await;
        assert_eq!(changed.status(), StatusCode::CREATED, "{}", changed.text());
        let id = item.as_str().expect("an identifier");
        assert_eq!(
            changed.headers()["location"],
            format!("/v1/content/{id}/versions/{number}")
        );
        let changed: Value = changed.json();
        assert_eq!(changed["version"], number);
        assert_eq!(changed["root"], first["root"]);
        assert_eq!(version(&instance, author, item, number).await, changed);
        assert_eq!(changed["question"]["text"], format!("<p>{text}</p>"));
    }
    assert_eq!(version(&instance, &session, item, 1).await, first);

    let repeated = change(
        &instance,
        &other,
        (item, 1),
        &worded("Which one?"),
        "change-2",
    )
    .await;
    assert_eq!(repeated.status(), StatusCode::CREATED);
    assert_eq!(repeated.json::<Value>()["version"], 2);
    let reused = change(
        &instance,
        &other,
        (item, 1),
        &worded("Another?"),
        "change-2",
    )
    .await;
    assert_eq!(reused.json::<Value>()["code"], "idempotency_key_reused");

    let id = item.as_str().expect("an identifier");
    let written = |version| {
        (
            "content.write".to_owned(),
            format!("{id}/versions/{version}"),
        )
    };
    let mut records = recorded(&instance, &session).await;
    records.sort();
    assert_eq!(records, [written(1), written(2), written(3)]);
    let trail = instance
        .read("/v1/audit-records?action=content.write", &session)
        .await;
    let actor = |version: &str| {
        let records = trail["data"].as_array().expect("a page");
        let of_version = |record: &&Value| record["resource"] == format!("{id}/versions/{version}");
        records.iter().find(of_version).expect("a record")["actor"].clone()
    };
    let me = instance.read("/v1/me", &session).await;
    let colleague = instance.read("/v1/me", &other).await;
    assert_eq!(
        [actor("1"), actor("2")],
        [me["id"].clone(), colleague["id"].clone()]
    );
    assert!(!trail.to_string().contains("planet"), "{trail}");
}

/// The document of version `number` of the item of `question`, as the
/// kernel asked with `credential` holds it.
pub(crate) async fn document(
    credential: &IssuedCredential,
    question: &Value,
    number: u32,
) -> String {
    let item = question["id"].as_str().expect("an identifier");
    crate::support::kernel(credential)
        .read_content_version(&ItemId::from(item.to_owned()), number)
        .await
        .expect("the version")
}

#[tokio::test]
async fn a_change_of_what_the_item_bank_lacks_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let stored = created(&instance, &session, &red_planet()).await;
    let missing = json!("itm_00000000000000000000000001");
    for item in [(&stored["id"], 2), (&missing, 1)] {
        let refused = change(&instance, &session, item, &red_planet(), "missing").await;
        assert_eq!(
            refused.status(),
            StatusCode::NOT_FOUND,
            "{}",
            refused.text()
        );
    }
    let id = stored["id"].as_str().expect("an identifier");
    let latest = instance
        .read(&format!("/v1/questions/{id}"), &session)
        .await;
    assert_eq!(latest["version"], 1);
}

/// platform/questions#Question of a published examination corrected
/// platform/questions#Option moved
/// platform/results#Answers after a correction that moves the options
#[tokio::test]
async fn a_correction_reaches_an_examination_by_a_rescoring_alone() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let mut lettered = red_planet();
    lettered["look"] = json!({ "labels": "capital_letters" });
    let question = created(&instance, &session, &lettered).await;
    let test = test_of(&instance, &session, &question["id"]).await;
    let examination = examination_of(&instance, &session, (&test, 1), &open_window()).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;

    let mut corrected = lettered;
    let options = corrected["options"].as_array_mut().expect("the options");
    options.rotate_right(1);
    corrected["right"] = json!("D");
    let (instance, session) = (&published.instance, &published.session);
    let stored = change(instance, session, (&question["id"], 1), &corrected, "moved").await;
    assert_eq!(stored.status(), StatusCode::CREATED, "{}", stored.text());

    let entry_token = published.enter(published.codes[0].0).await;
    let admitted = published.admit(published.codes[0].0).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let path = ["v1", "attempts", &attempt, "item"];
    let shown = send_as_candidate(&token, Method::GET, &path, None).await;
    let markup = shown["markup"].as_str().expect("the markup");
    assert!(markup.find("Venus") < markup.find("Saturn"), "{markup}");
    take(&token, &attempt, &["D"], None).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let score = async || {
        let path = format!("/v1/attempts/{attempt}/result");
        let result = published.instance.read(&path, &administrator).await;
        result["outcomes"][0]["value"]["base"]["float"].clone()
    };
    assert_eq!(score().await, 0.0);

    let path = format!("/v1/examinations/{}/rescoring", published.examination);
    let version = json!({ "item": question["id"], "version": 2, "reason": "Wrong key" });
    instance
        .post(path.as_str(), &administrator, &version)
        .await
        .json_with(StatusCode::ACCEPTED);
    within(Duration::from_secs(30), async || score().await == 1.0).await;

    let examination = format!("/v1/examinations/{}", published.examination);
    within(Duration::from_secs(30), async || {
        let shown: Value = instance.read(&examination, &administrator).await;
        shown["rescoring"].is_null()
    })
    .await;
    let path = format!("{examination}/results/answers");
    let exported = instance.get(&path, &administrator).await;
    assert_eq!(exported.columns(["answer", "right_answer"]), [["D"; 2]]);
}

/// platform/results#Answers after a correction that rewords an option
/// platform/results#Answers after a correction that takes out the option chosen
#[tokio::test]
async fn an_answer_keeps_the_words_that_its_candidate_chose() {
    let signed_in = signed_in(&[Role::Author, Role::Administrator]).await;
    let mut wrong = red_planet();
    wrong["options"][1]["text"] = json!("Mercury");
    wrong["right"] = json!("A");
    let questions = stored(&signed_in.0, &signed_in.1, &[wrong]).await;
    let (published, (_, token, attempt)) = examined(signed_in, &questions, &open_window()).await;
    take(&token, &attempt, &["B"], None).await;
    published.completed(1).await;
    let (instance, session) = (&published.instance, &published.session);
    let question = &questions[0]["id"];
    let mut without = red_planet();
    let options = without["options"].as_array_mut().expect("the options");
    options.remove(1);
    without["right"] = json!("D");

    for (version, corrected, right, is_right) in [
        (2, red_planet(), "Mars", "true"),
        (3, without, "Saturn", "false"),
    ] {
        let stored = change(
            instance,
            session,
            (question, version - 1),
            &corrected,
            right,
        )
        .await;
        assert_eq!(stored.status(), StatusCode::CREATED, "{}", stored.text());
        let replacement = json!({ "item": question, "version": version, "reason": "Wrong option" });
        rescore(&published, session, &replacement).await;

        let path = format!("/v1/examinations/{}/results/answers", published.examination);
        let exported = instance.get(&path, session).await;
        assert_eq!(
            exported.columns(["answer", "right_answer", "correct"]),
            [["Mercury", right, is_right]]
        );
        let path = format!("/v1/attempts/{attempt}/result");
        let item = instance.read(&path, session).await["items"][0].clone();
        assert_eq!(
            (&item["chosen_labels"], &item["correct_labels"]),
            (&json!(["Mercury"]), &json!([right]))
        );
    }
}

/// A package of one item at `items/planet.xml`, a choice of the red planet
/// scored by the standard template, with `more` after its declarations.
fn imported(more: &str) -> Vec<(String, Vec<u8>)> {
    let item = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planet" title="The red planet" adaptive="false" time-dependent="false" xml:lang="en">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>B</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>{more}
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is red?</qti-prompt>
      <qti-simple-choice identifier="A">Venus</qti-simple-choice>
      <qti-simple-choice identifier="B">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#
    );
    package_of("planets", &[("items/planet.xml".to_owned(), item)])
}

/// [`imported`], of the item about a passage that states the year of Mars as
/// `year`.
fn about_passage(year: &str) -> Vec<(String, Vec<u8>)> {
    let mut files =
        imported(r#"<qti-assessment-stimulus-ref identifier="passage" href="passage.xml"/>"#);
    let (_, manifest) = files.last_mut().expect("the manifest");
    let listed = String::from_utf8(manifest.clone()).expect("a manifest is UTF-8");
    let resource = r#"<resource identifier="passage" type="imsqti_stimulus_xmlv3p0" href="items/passage.xml"><file href="items/passage.xml"/></resource></resources>"#;
    *manifest = listed.replace("</resources>", resource).into_bytes();
    let passage = format!(
        r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="Mars" xml:lang="en">
  <qti-stimulus-body><p>Mars orbits the Sun in {year}.</p></qti-stimulus-body>
</qti-assessment-stimulus>"#
    );
    files.push(("items/passage.xml".to_owned(), passage.into_bytes()));
    files
}

/// platform/questions#Setting without a member
#[tokio::test]
async fn a_change_of_an_imported_item_keeps_the_setting_that_no_member_names() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let mut files = imported("");
    let (_, item) = files.first_mut().expect("the item");
    let document_of = String::from_utf8(item.clone()).expect("an item is UTF-8");
    let hidden = r#"class="qti-input-control-hidden" max-choices="1""#;
    *item = document_of
        .replace(r#"max-choices="1""#, hidden)
        .into_bytes();
    let item = imported_item(&instance, &session, &files).await;
    let held = version(&instance, &session, &item, 1).await;
    let mut question = held["question"].clone();
    question["text"] = json!("Which planet is the red one?");

    let changed = change(&instance, &session, (&item, 1), &question, "changed").await;

    assert_eq!(changed.status(), StatusCode::CREATED, "{}", changed.text());
    let stored = document(&credential, &held, 2).await;
    assert!(
        stored.contains(r#"class="qti-input-control-hidden""#),
        "{stored}"
    );
    assert!(stored.contains("the red one?"), "{stored}");
}

/// The item that an import of `files` with `session` stores.
async fn imported_item(instance: &Instance, session: &str, files: &[(String, Vec<u8>)]) -> Value {
    let imported = import_package(instance, session, files).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let listed = instance.read("/v1/content?kind=item", session).await;
    listed["data"][0]["id"].clone()
}

/// platform/questions#Imported choice item
/// platform/item-bank#Change previewed
#[tokio::test]
async fn an_imported_choice_item_is_previewed_and_changed_as_a_question() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let item = imported_item(&instance, &session, &imported("")).await;
    let held = version(&instance, &session, &item, 1).await;
    assert_eq!(held["path"], "items/planet.xml");
    let mut question = held["question"].clone();
    assert_eq!(
        question,
        json!({
            "kind": "one_answer",
            "title": "The red planet",
            "language": "en",
            "text": "Which planet is red?",
            "options": [{ "id": "A", "text": "Venus" }, { "id": "B", "text": "Mars" }],
            "right": "B",
            "points": 1,
        })
    );

    question["text"] = json!("Which planet is the red one?");
    let mut change_of_1 = question.clone();
    change_of_1["version"] = json!(1);
    let previewed = json!({ "item": item, "change": change_of_1 });
    // Two previews at once stand in the root of the item.
    for _ in 0..2 {
        let attempt = PreviewAttempt::of(&instance, &session, &previewed).await;
        let shown = attempt.item().await;
        let markup = shown["markup"].as_str().expect("the markup");
        assert!(markup.contains("the red one?"), "{markup}");
    }
    let id = item.as_str().expect("an identifier");
    let latest = instance
        .read(&format!("/v1/questions/{id}"), &session)
        .await;
    assert_eq!(latest["version"], 1);

    let changed = change(&instance, &session, (&item, 1), &question, "changed").await;
    assert_eq!(changed.status(), StatusCode::CREATED, "{}", changed.text());
    let latest = instance
        .read(&format!("/v1/questions/{id}"), &session)
        .await;
    assert_eq!(
        (&latest["version"], &latest["path"]),
        (&json!(2), &held["path"])
    );
    assert_eq!(latest["question"], question);
}

/// platform/questions#Question changed while a later one was imported
/// platform/questions#Passage changed while a later one was imported
#[tokio::test]
async fn a_change_begun_before_an_import_is_stored_where_candidates_are_shown_it() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let first = imported_item(&instance, &session, &about_passage("687 days")).await;
    let begun = version(&instance, &session, &first, 1).await;
    let passages = instance.read("/v1/content?kind=stimulus", &session).await;
    let passage = passages["data"][0]["id"].as_str().expect("an identifier");
    let item = imported_item(&instance, &session, &about_passage("687 Earth days")).await;
    assert_eq!(item, first);
    let shown = async || {
        let questions = [json!({ "id": item })];
        let test = test_of_questions(&instance, &session, &questions).await;
        let attempt = PreviewAttempt::start(&instance, &session, &test, 1).await;
        attempt.item().await.to_string()
    };

    // The author adds a picture to each, in the root they began in.
    let in_root = format!("?root={}", begun["root"].as_str().expect("a root"));
    let picture = async |key: &str| {
        let stored = store(&instance, &session, &in_root, MARS, key).await;
        place(&stored).1
    };
    let is_there = async |changed: &Value, picture: &str| {
        let root = changed["root"].as_str().expect("a root");
        let path = format!("/v1/question-files/{root}/{picture}");
        instance.get(&path, &session).await.status() == StatusCode::OK
    };

    let mars = picture("mars").await;
    let mut question = begun["question"].clone();
    question["text"] = json!(format!(
        r#"<p>Which planet is the red one? <img src="../{mars}" alt="Mars"/></p>"#
    ));
    let changed = change(&instance, &session, (&item, 1), &question, "question").await;
    let changed: Value = changed.json_with(StatusCode::CREATED);
    assert!(is_there(&changed, &mars).await, "{changed}");
    assert_eq!(
        (&changed["version"], &changed["passage"]),
        (&json!(3), &json!(passage))
    );
    let read = shown().await;
    assert!(read.contains("the red one?"), "{read}");
    assert!(read.contains("687 Earth days"), "{read}");

    let orbit = picture("orbit").await;
    let corrected =
        format!(r#"Mars orbits the Sun in 686.98 days. <img src="../{orbit}" alt="Mars"/>"#);
    let mut corrected = rivers(&corrected);
    corrected["version"] = json!(1);
    let path = format!("/v1/passages/{passage}/versions");
    let changed = instance.post(&path, &session, &corrected).await;
    let changed: Value = changed.json_with(StatusCode::CREATED);
    assert_eq!(changed["version"], 3);
    assert!(is_there(&changed, &orbit).await, "{changed}");
    let read = shown().await;
    assert!(read.contains("686.98 days"), "{read}");
}

/// [`about_passage`], where the question and the passage each show the picture
/// `image1.png`, of `drawn`, and the question a logo besides.
fn with_picture(drawn: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut files = about_passage("687 days");
    let pictures = r#"<file href="items/image1.png"/><file href="items/logo.png"/>"#;
    for (path, file) in &mut files {
        let text = String::from_utf8(file.clone()).expect("each file is UTF-8");
        let (before, more) = match path.as_str() {
            "items/planet.xml" => (
                "</qti-prompt>",
                r#"<img src="image1.png" alt="Map"/><img src="logo.png" alt=""/>"#,
            ),
            "items/passage.xml" => ("</p>", r#"<img src="image1.png" alt="Map"/>"#),
            _ => ("</resource>", pictures),
        };
        *file = text
            .replace(before, &format!("{more}{before}"))
            .into_bytes();
    }
    files.push(("items/image1.png".to_owned(), drawn.to_vec()));
    files.push(("items/logo.png".to_owned(), MARS.to_vec()));
    files
}

/// platform/questions#Another picture imported under the same name
#[tokio::test]
async fn a_change_shows_its_own_picture_where_an_import_put_another_in_its_place() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let moon = [MARS, b"moon"].concat();
    let item = imported_item(&instance, &session, &with_picture(MARS)).await;
    assert_eq!(
        imported_item(&instance, &session, &with_picture(&moon)).await,
        item
    );
    let listed = instance.read("/v1/content?kind=stimulus", &session).await;
    let passage = listed["data"][0]["id"].as_str().expect("an identifier");
    // The name and the bytes of each picture of what `of` names in `held`.
    let pictures = async |held: &Value, of: &str| {
        let root = held["root"].as_str().expect("a root");
        let text = held[of]["text"].as_str().expect("a text");
        let names = text.split("src=\"").skip(1);
        let mut shown = Vec::new();
        for name in names.filter_map(|rest| rest.split('"').next()) {
            let path = format!("/v1/question-files/{root}/items/{name}");
            let file = instance.get(&path, &session).await;
            assert_eq!(file.status(), StatusCode::OK, "{path}");
            shown.push((name.to_owned(), file.body().to_vec()));
        }
        shown
    };

    let begun = version(&instance, &session, &item, 1).await;
    let mut question = begun["question"].clone();
    question["title"] = json!("Mars, on a map");
    let changed = change(&instance, &session, (&item, 1), &question, "question").await;
    let changed: Value = changed.json_with(StatusCode::CREATED);
    let path = format!("/v1/passages/{passage}");
    let mut other = instance.read(&format!("{path}?version=1"), &session).await["passage"].take();
    other["title"] = json!("The year of Mars");
    other["version"] = json!(1);
    let versions = format!("{path}/versions");
    let answer = instance.post(&versions, &session, &other).await;
    let answer: Value = answer.json_with(StatusCode::CREATED);

    let read = [
        version(&instance, &session, &item, 2).await,
        version(&instance, &session, &item, 3).await,
    ];
    assert_eq!(read[1]["question"], changed["question"]);
    let [imported, stored] = [
        pictures(&read[0], "question").await,
        pictures(&read[1], "question").await,
    ];
    let logo = ("logo.png".to_owned(), MARS.to_vec());
    assert_eq!(imported, [("image1.png".to_owned(), moon), logo.clone()]);
    assert_eq!((&stored[0].1[..], &stored[1]), (MARS, &logo));
    let read = instance.read(&path, &session).await;
    assert_eq!(
        (&read["version"], &read["passage"]),
        (&json!(3), &answer["passage"])
    );
    assert_eq!(pictures(&read, "passage").await[0].1, MARS);
}

/// platform/questions#Slider item
/// platform/questions#Style sheet of an imported item
/// platform/questions#Weights of an item
#[tokio::test]
async fn an_item_that_holds_more_than_a_question_is_refused_naming_it_and_stays() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let sample = provatia_service_testing::content::package_files("sample");
    let (_, slider) = sample
        .iter()
        .find(|(path, _)| path == "items/slider/step/item.xml")
        .expect("the slider item");
    let slider = String::from_utf8(slider.clone()).expect("an item is UTF-8");
    let slider = package_of("sliders", &[("slider.xml".to_owned(), slider)]);
    let mut styled = imported(r#"<qti-stylesheet href="planet.css" type="text/css"/>"#);
    let (_, manifest) = styled.last_mut().expect("the manifest");
    let listed = String::from_utf8(manifest.clone()).expect("a manifest is UTF-8");
    let file = r#"<file href="items/planet.xml"/>"#;
    let with_style = format!(r#"{file}<file href="items/planet.css"/>"#);
    *manifest = listed.replace(file, &with_style).into_bytes();
    styled.push(("items/planet.css".to_owned(), b"p { color: red }".to_vec()));
    let mut weighed = imported(
        r#"<qti-outcome-declaration identifier="IRT_B" cardinality="single" base-type="float"><qti-default-value><qti-value>0.7</qti-value></qti-default-value></qti-outcome-declaration>"#,
    );
    let (_, item) = weighed.first_mut().expect("the item");
    // An item of its own, not the next version of the one with the style sheet.
    let own = String::from_utf8_lossy(item).replace(r#""planet" title"#, r#""weighed" title"#);
    *item = own.into_bytes();
    for (key, files, named) in [
        ("slider", slider, "slider"),
        ("styled", styled, "stylesheet"),
        ("weighed", weighed, "the weight IRT_B, measured for it"),
    ] {
        let item = imported_item(&instance, &session, &files).await;
        let id = item.as_str().expect("an identifier").to_owned();
        let question = json!({ "id": item });
        let before = document(&credential, &question, 1).await;
        let read = instance.get(&format!("/v1/questions/{id}"), &session).await;
        let changed = change(&instance, &session, (&item, 1), &red_planet(), key).await;
        let mut previewed = red_planet();
        previewed["version"] = json!(1);
        let previewed = json!({ "item": item, "change": previewed });
        let previewed = instance.post("/v1/previews", &session, &previewed).await;
        for refused in [read, changed, previewed] {
            assert_eq!(
                refused.status(),
                StatusCode::CONFLICT,
                "{named}: {}",
                refused.text()
            );
            let problem: Value = refused.json();
            assert_eq!(problem["code"], "question_not_editable");
            let errors = problem["errors"]
                .as_array()
                .expect("what stands in the way");
            let names = |error: &Value| error["detail"].to_string().contains(named);
            assert!(errors.iter().any(names), "{named}: {problem}");
        }
        assert_eq!(document(&credential, &question, 1).await, before);
        let path = format!("/v1/content/{id}");
        assert_eq!(instance.read(&path, &session).await["version"], 1);
    }
}
