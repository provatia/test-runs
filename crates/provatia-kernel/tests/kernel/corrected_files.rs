//! Content whose document stayed as it was, and what it presents did not: a
//! picture, a file that a stylesheet or a module loads, or the stimulus of a
//! question. What of it counts as corrected in a delivery, and who is shown it
//! once the delivery is rescored.

use std::collections::BTreeSet;
use std::path::Path;

use provatia_service_testing::content::package_files;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::corrected_passages::{
    id, passage, planets, questions, read, rescore, rescore_once, revise, started_of,
};
use crate::rescoring::{delivery, result};
use crate::support::CandidateAttempt;
use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, section,
    section_ref, test, with_resources,
};

/// The pictures of [`exhibition`], each named for what shows it.
const PICTURES: [&str; 6] = [
    "passage", "question", "feedback", "ground", "test", "section",
];

/// The markup of the picture named `name` of a document of the package's root.
fn shown(name: &str) -> String {
    format!(r#"<p><img src="pictures/{name}.svg" alt="{name}"/></p>"#)
}

/// A rubric block that shows a candidate the picture named `name`.
fn rubric(name: &str) -> String {
    let picture = shown(name);
    format!(
        r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body>{picture}</qti-content-body></qti-rubric-block>"#
    )
}

/// The first question, about the passage.
fn first() -> String {
    let body = format!("<qti-item-body>{}", shown("question"));
    item("one", "one", Some("p.xml")).replace("<qti-item-body>", &body)
}

/// The second question, which shows a picture once it is answered, and whose
/// stylesheet loads one.
fn second() -> String {
    let declared = r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"><qti-default-value><qti-value>shown</qti-value></qti-default-value></qti-outcome-declaration>
  <qti-stylesheet href="styles/two.css" type="text/css"/>
  <qti-item-body>"#;
    let feedback = format!(
        r#"<qti-modal-feedback outcome-identifier="FEEDBACK" identifier="shown" show-hide="show"><qti-content-body>{}</qti-content-body></qti-modal-feedback></qti-assessment-item>"#,
        shown("feedback")
    );
    item("two", "two", None)
        .replace("<qti-item-body>", declared)
        .replace("</qti-assessment-item>", &feedback)
}

/// The package of a test of two questions, the second in a section document,
/// each document of which shows a picture of its own: teal for the one named
/// `teal`, and red for the others.
fn exhibition(teal: &str) -> Vec<(String, Vec<u8>)> {
    let passage = passage("two moons").replace(
        "<qti-stimulus-body>",
        &format!("<qti-stimulus-body>{}", shown("passage")),
    );
    let set = rubric("section")
        + r#"<qti-assessment-item-ref identifier="I2" href="two.xml"><qti-item-session-control show-feedback="true"/></qti-assessment-item-ref>"#;
    let whole = rubric("test") + &item_ref("I1", "one.xml") + &section_ref("S2", "set.xml");
    let style = "p { background: url(../pictures/ground.svg) }".to_owned();
    let mut resources = vec![
        (STIMULUS_TYPE, "p.xml".to_owned(), passage),
        (ITEM_TYPE, "one.xml".to_owned(), first()),
        (ITEM_TYPE, "two.xml".to_owned(), second()),
        (
            SECTION_TYPE,
            "set.xml".to_owned(),
            section("set", "A set", &set),
        ),
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &whole)),
        ("webcontent", "styles/two.css".to_owned(), style),
    ];
    resources.extend(PICTURES.map(|name| {
        let colour = if name == teal { "teal" } else { "red" };
        let picture = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9" fill="{colour}"><title>{name}</title></svg>"#
        );
        ("webcontent", format!("pictures/{name}.svg"), picture)
    }));
    package(&resources)
}

/// The corrected content of the delivery of `attempt`: of each, its kind,
/// title, and version, and of the test the items it replaces, the titles of the
/// stimuli it brings, and whether it shows other files.
async fn corrected(attempt: &CandidateAttempt) -> Vec<Value> {
    let path = format!("/v1/deliveries/{}/corrected-content", attempt.delivery);
    let page = attempt.tenant.client.get(&path).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.text());
    let listed = page.json()["data"]
        .as_array()
        .expect("the page's data")
        .clone();
    let mut listed: Vec<Value> = listed
        .iter()
        .map(|row| {
            let members = |name: &str, member: &str| -> Option<Vec<Value>> {
                let members = row[name].as_array()?.iter();
                Some(members.map(|it| it[member].clone()).collect())
            };
            json!([
                row["kind"],
                row["title"],
                row["version"],
                members("items", "item"),
                members("stimuli", "title"),
                row["other_files"]
            ])
        })
        .collect();
    listed.sort_by_key(ToString::to_string);
    listed
}

/// The names of the teal pictures among those that `attempt`, which is at the
/// first question, is shown until it has answered the second.
async fn teal_shown(attempt: &CandidateAttempt) -> BTreeSet<String> {
    let first = attempt.view().await;
    attempt.move_from("I1", "next").await;
    let second = attempt.view().await;
    let saved = attempt.save("I2", "answer", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let submitted = attempt.submit("I2", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    let views = format!("{first} {second} {}", submitted.json());
    let urls: BTreeSet<&str> = views
        .split('<')
        .filter(|element| {
            ["img ", "qti-stylesheet "]
                .iter()
                .any(|name| element.starts_with(name))
        })
        .filter_map(|element| {
            let mut parts = element.split(['"', '\\']);
            parts.find(|part| part.starts_with("/v1/assets/"))
        })
        .collect();
    assert_eq!(urls.len(), PICTURES.len(), "{views}");
    let api = &attempt.tenant.client.api;
    let mut teal = BTreeSet::new();
    for url in urls {
        // What a browser makes of the reference that the stylesheet holds.
        let url = url.replace("styles/two.css", "pictures/ground.svg");
        let picture = api.load(&url).await;
        assert_eq!(picture.status, StatusCode::OK, "{url}: {}", picture.text());
        let text = picture.text().to_owned();
        if text.contains("teal") {
            let title = text.split("<title>").nth(1);
            let title = title.and_then(|rest| rest.split('<').next());
            teal.insert(title.expect("a title").to_owned());
        }
    }
    teal
}

/// kernel/results#Picture that a package brings anew
/// kernel/results#Package imported again as it was
/// kernel/results#Picture of the instructions
/// kernel/content-repository#Package that brings an earlier picture back
#[tokio::test]
async fn a_picture_that_alone_changed_is_a_correction_shown_to_whoever_starts_later() {
    for name in PICTURES {
        let (ended, _) = started_of(&exhibition("")).await;
        let client = &ended.tenant.client;
        assert_eq!(teal_shown(&ended).await, BTreeSet::new());
        assert_eq!(ended.end().await.status, StatusCode::OK);
        let before = result(client, &ended).await;
        let begun = ended.start_for("begun").await;
        client.import(&exhibition("")).await;
        assert_eq!(corrected(&ended).await, [json!(null); 0], "{name}");

        let import = client.import(&exhibition(name)).await.json();
        let of_test = |stimuli: &[&str], other_files: bool| {
            json!(["test", "Planets", 2, [], stimuli, other_files])
        };
        let of_item = |title: &str| json!(["item", title, 2, null, null, null]);
        let expected = match name {
            "passage" => of_test(&["Mars"], false),
            "question" => of_item("one"),
            "feedback" | "ground" => of_item("two"),
            _ => of_test(&[], true),
        };
        assert_eq!(corrected(&ended).await, [expected], "{name}: {import}");
        rescore_once(&ended, &json!({ "test_version": 2 }), 1).await;
        assert_eq!(corrected(&ended).await, [json!(null); 0], "{name}");

        let later = ended.start_for("later").await;
        assert_eq!(teal_shown(&later).await, BTreeSet::from([name.to_owned()]));
        assert_eq!(teal_shown(&begun).await, BTreeSet::new(), "{name}");
        let after = result(client, &ended).await;
        for score in ["/items/0/outcomes", "/items/1/outcomes", "/test_outcomes"] {
            assert!(before.pointer(score).is_some(), "{score}: {before}");
            assert_eq!(after.pointer(score), before.pointer(score), "{name}");
        }

        // The package from before the correction brings the picture back.
        let back = client.import(&exhibition("")).await.json();
        let restored = back["restored"].as_array().expect("what came back");
        assert_eq!(restored.len(), 1, "{name}: {back}");
        assert_eq!(restored[0]["version"], 1, "{name}: {back}");
        assert_eq!(corrected(&ended).await.len(), 1, "{name}");
    }
}

/// kernel/results#Picture changed and changed back
#[tokio::test]
async fn a_picture_that_is_again_what_the_delivery_shows_is_no_correction() {
    let (begun, _) = started_of(&exhibition("")).await;
    let client = &begun.tenant.client;
    for (teal, count) in [("question", 1), ("", 0), ("test", 1), ("", 0)] {
        client.import(&exhibition(teal)).await;
        assert_eq!(corrected(&begun).await.len(), count, "{teal}");
    }
}

/// `files`, whose picture named `name` has another name.
fn renamed(name: &str, mut files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let named = format!("pictures/{name}");
    for (path, bytes) in &mut files {
        *path = path.replace(&named, "pictures/mars");
        if Path::new(path).extension() == Some("xml".as_ref()) {
            let text = String::from_utf8_lossy(bytes);
            *bytes = text.replace(&named, "pictures/mars").into_bytes();
        }
    }
    files
}

/// kernel/results#Picture renamed with its question
#[tokio::test]
async fn a_picture_renamed_with_its_document_is_shown_to_whoever_starts_later() {
    let (begun, _) = started_of(&exhibition("")).await;
    let client = &begun.tenant.client;
    client.import(&renamed("section", exhibition(""))).await;
    assert_eq!(corrected(&begun).await, [json!(null); 0]);
    client
        .import(&renamed("question", exhibition("question")))
        .await;
    let one = json!(["item", "one", 2, null, null, null]);
    assert_eq!(corrected(&begun).await, [one]);
    rescore_once(&begun, &json!({ "test_version": 3 }), 1).await;
    let later = begun.start_for("later").await;
    assert_eq!(
        teal_shown(&later).await,
        BTreeSet::from(["question".to_owned()])
    );
    assert_eq!(teal_shown(&begun).await, BTreeSet::new());
}

/// kernel/results#File that a module may load
/// kernel/results#Question with a module that a client stores in another root
#[tokio::test]
async fn a_question_with_a_module_is_corrected_where_the_module_may_load_another_file() {
    let of = |data: &str, colour: &str| {
        let shown = r#"<qti-item-body><p><img src="../other.svg" alt="Mars"/></p>"#;
        let other = item("other", "Other", None).replace("<qti-item-body>", shown);
        let picture = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9" fill="{colour}"/>"#
        );
        with_resources(
            package_files("moons"),
            &[
                (ITEM_TYPE, "items/other.xml".to_owned(), other),
                ("webcontent", "data/moons.json".to_owned(), data.to_owned()),
                ("webcontent", "other.svg".to_owned(), picture),
            ],
        )
    };
    let (begun, first) = started_of(&of("[2]", "red")).await;
    let client = &begun.tenant.client;
    let again = client.import(&of("[2]", "teal")).await.json();
    let version = |import: &Value| import["items"][0]["version"].clone();
    assert_eq!(id(&again, "items", 0), id(&first, "items", 0));
    assert_eq!((version(&first), version(&again)), (json!(1), json!(2)));
    assert_eq!(corrected(&begun).await, [json!(null); 0]);

    client.import(&of("[2, 95]", "teal")).await;
    let listed = corrected(&begun).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!((&listed[0][0], &listed[0][2]), (&json!("item"), &json!(3)));

    // The files as they were, and then the document alone.
    let back = client.import(&of("[2]", "red")).await.json();
    assert_eq!(corrected(&begun).await, [json!(null); 0]);
    let moons = package_files("moons");
    let mut documents = moons.iter().filter(|(path, _)| path == "items/moons.xml");
    let (path, document) = documents.next().expect("the question");
    let document = String::from_utf8_lossy(document);
    for (import, listed) in [(&first, 0), (&back, 1)] {
        let root = import["root"].as_str().expect("a root");
        revise(
            &begun,
            id(&first, "items", 0),
            (root, path.as_str()),
            &document,
        )
        .await;
        assert_eq!(corrected(&begun).await.len(), listed);
    }
}

/// kernel/results#Passage of another identifier
#[tokio::test]
async fn a_passage_of_another_identifier_comes_with_the_test_that_pins_it() {
    let of = |name: &str, what: &str| {
        let whole = planets("one.xml", "two.xml");
        let mut documents = questions(what, &[(TEST_TYPE, "test.xml", whole)]);
        for (kind, _, document) in &mut documents {
            if *kind == STIMULUS_TYPE {
                let named = format!(r#"identifier="{name}""#);
                *document = document.replace(r#"identifier="passage""#, &named);
            }
        }
        package(&documents)
    };
    let (begun, first) = started_of(&of("passage", "two moons")).await;
    let client = &begun.tenant.client;
    client.import(&of("moons", "three moons")).await;
    let items = [0, 1].map(|index| id(&first, "items", index));
    let expected = [
        json!(["item", "one", 2, null, null, null]),
        json!(["item", "two", 2, null, null, null]),
        json!(["test", "Planets", 2, items, ["Mars"], false]),
    ];
    assert_eq!(corrected(&begun).await, expected);
    let alone = json!({ "item": items[0], "version": 2 });
    let refused = rescore(&begun, &alone).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);

    rescore_once(&begun, &json!({ "test_version": 2 }), 1).await;
    let later = begun.start_for("later").await;
    assert_eq!(read(&later).await, ["three moons"; 2]);
    assert_eq!(read(&begun).await, ["two moons"; 2]);
    assert_eq!(corrected(&begun).await, [json!(null); 0]);
    let replacements = &delivery(client, &begun).await["replacements"];
    assert_eq!(
        replacements.as_array().map(Vec::len),
        Some(2),
        "{replacements}"
    );
}

/// A version of the test that scores otherwise leads to its section document by
/// another path than the delivered one does.
///
/// kernel/results#Section document of another name
#[tokio::test]
async fn the_instructions_of_a_section_document_outlast_its_renaming() {
    let of = |path: &'static str, weight: &str| {
        let set = section(
            "set",
            "A set",
            &(rubric("section") + &item_ref("I2", "two.xml")),
        );
        let weighted = format!(
            r#"<qti-assessment-item-ref identifier="I1" href="one.xml"><qti-weight identifier="W" value="{weight}"/></qti-assessment-item-ref>"#
        );
        let whole = test("planets", &(weighted + &section_ref("S2", path)));
        let others = [(SECTION_TYPE, path, set), (TEST_TYPE, "test.xml", whole)];
        let mut documents = questions("two moons", &others);
        let picture = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>"#;
        let place = "pictures/section.svg".to_owned();
        documents.push(("webcontent", place, picture.to_owned()));
        package(&documents)
    };
    let (begun, _) = started_of(&of("set.xml", "1")).await;
    begun.tenant.client.import(&of("group.xml", "2")).await;
    rescore_once(&begun, &json!({ "test_version": 2 }), 1).await;
    for attempt in [&begun, &begun.start_for("later").await] {
        attempt.move_from("I1", "next").await;
        let view = attempt.view().await;
        let instructions = view["rubric_blocks"].as_array().map(Vec::len);
        assert_eq!(instructions, Some(1), "{view}");
    }
}

/// kernel/results#Passage that the test pins later than a question finds it
#[tokio::test]
async fn a_passage_waits_only_where_it_is_later_than_the_test_pins_it() {
    let whole = planets("one.xml", "two.xml");
    let files = package(&questions(
        "two moons",
        &[(TEST_TYPE, "test.xml", whole.clone())],
    ));
    let (begun, first) = started_of(&files).await;
    let root = first["root"].as_str().expect("a root");
    // The questions find version 2, which this import stores, and the test
    // version 3, which its own root holds.
    let revised = package(&questions("three moons", &[]));
    let import = begun.tenant.client.import(&revised).await;
    assert_eq!(import.status, StatusCode::CREATED);
    revise(
        &begun,
        id(&first, "stimuli", 0),
        (root, "p.xml"),
        &passage("four moons"),
    )
    .await;
    revise(&begun, id(&first, "tests", 0), (root, "test.xml"), &whole).await;
    let of_test = json!(["test", "Planets", 2, [], ["Mars"], false]);
    assert_eq!(corrected(&begun).await, [of_test]);
}

/// kernel/results#Version that a client stores in another root
#[tokio::test]
async fn a_document_stored_again_is_a_correction_where_its_picture_is_another() {
    let (begun, first) = started_of(&exhibition("")).await;
    let client = &begun.tenant.client;
    let two = id(&first, "items", 1);
    let root = first["root"].as_str().expect("a root");
    revise(&begun, two, (root, "two.xml"), &second()).await;
    for (teal, listed) in [("", 0), ("ground", 1)] {
        let root = client.create_root().await;
        for (path, bytes) in exhibition(teal) {
            if path.starts_with("pictures/") || path.starts_with("styles/") {
                let stored = client
                    .upload(&root, &path, "text/plain", &bytes, None)
                    .await;
                assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
            }
        }
        revise(&begun, two, (&root, "two.xml"), &second()).await;
        assert_eq!(corrected(&begun).await.len(), listed, "{teal}");
    }
}
