//! A test written through the API alone that uses each feature the Advanced
//! level asks of an authoring tool, as it is exported and imported.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read as _};
use std::path::Path;
use std::process::Command;

use provatia_kernel_client::{ContentKind, ResourceId};
use provatia_kernel_testing::IssuedCredential;
use provatia_platform::access::Role;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;
use zip::ZipArchive;

use crate::help_and_videos::{CAPTIONS, VIDEO, helped};
use crate::instance::{Instance, SendChecked};
use crate::kinds_of_question::stored;
use crate::question_files::{MARS, place, store};
use crate::support::questions_of_each_kind::{kinds, marked_kinds, question};
use crate::support::{kernel, read, send, signed_in};

/// The features that sections 3.1.1 to 3.1.6 of the QTI 3 Conformance
/// Certification Guide ask at the Advanced level, those of delivery alone
/// left out, as the design decision "The editor and the assembly write what
/// the Advanced level requires" lists them.
const FEATURES: [&str; 41] = [
    "Q-2", "Q-5", "Q-6", "Q-8", "Q-10", "Q-11", "Q-12", "Q-13", "Q-20", "I-0", "I-1", "I-2", "I-4",
    "I-7", "I-8", "I-9a", "I-9b", "I-11", "I-14", "I-17", "I-18", "I-19", "I-20", "A-1", "A-13b",
    "A-15", "T-1", "T-2", "T-4", "T-5", "T-7", "T-9", "T-12", "T-13", "S-0", "S-1", "S-3", "S-4",
    "S-5", "S-7", "S-9",
];

/// The questions of the test: one of each kind, and those that hold a
/// formula, instructions, a style of the shared CSS, help with a word, and a
/// video with captions, and that are about a passage.
async fn questions(instance: &Instance, session: &str) -> Vec<Value> {
    let picture = place(&store(instance, session, "", MARS, "picture").await);
    let kinds = kinds(&picture);
    let mut questions: Vec<Value> = kinds.into_iter().map(|(question, ..)| question).collect();
    questions.extend(marked_kinds());
    let video = place(&store(instance, session, "", VIDEO, "video").await);
    let query = format!("?root={}", video.0);
    let captions = place(&store(instance, session, &query, CAPTIONS, "captions").await);
    questions.push(helped(&video, &captions.1));
    let passage = json!({
        "title": "The rivers of Mars", "language": "en", "text": "<p>Water ran there.</p>",
    });
    let request = (Method::POST, "/v1/passages");
    let passage = send(
        instance,
        session,
        request,
        Some(&passage),
        StatusCode::CREATED,
    )
    .await;
    let mut about = question("typed", &json!({ "answer": "number", "accepted": ["4"] }));
    about["passage"] = passage["id"].clone();
    about["instructions"] = json!("<p>Use a pencil and paper.</p>");
    about["text"] = json!(
        r#"<blockquote class="qti-bordered">Half of it.</blockquote><p>How far is <math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math> of 8?</p>"#
    );
    questions.push(about);
    stored(instance, session, &questions).await
}

/// The test of `questions`, the last of them in a question set, assembled
/// with `session`, each part, section, and rule of an assembly stated.
async fn assembled(instance: &Instance, session: &str, questions: &[Value]) -> Value {
    let items: Vec<Value> = questions
        .iter()
        .map(|question| json!({ "item": question["id"] }))
        .collect();
    let (of_set, alone) = items.split_last().expect("a question");
    let (first, others) = alone.split_first().expect("a question");
    let set = json!({ "title": "Rivers", "items": [of_set] });
    let request = (Method::POST, "/v1/question-sets");
    let set = send(instance, session, request, Some(&set), StatusCode::CREATED).await;
    let instructions = "<p>Work without a calculator.</p>";
    let assembly = json!({
        "title": "Mars, whole",
        "time_limit_seconds": 5400,
        "least_time_seconds": 60,
        "instructions": instructions,
        "scores_shown": { "total_label": "Total", "each": "topic", "without_topic_label": "Others" },
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "Mars",
            "rules": { "may_comment": true },
            "sections": [
                { "title": "First", "items": [first], "instructions": instructions, "rules": { "may_comment": false } },
                { "title": "Others", "items": others, "shuffle": true, "select": others.len() - 1 },
                { "question_set": set["id"] },
            ],
        }],
    });
    let request = (Method::POST, "/v1/tests");
    send(
        instance,
        session,
        request,
        Some(&assembly),
        StatusCode::CREATED,
    )
    .await
}

/// The package that `session` exports of version 1 of `test`.
async fn exported(instance: &Instance, session: &str, test: &Value) -> Vec<u8> {
    let answer = instance
        .with_session(Method::POST, "/v1/exports", session)
        .json(&json!({ "test": test, "test_version": 1 }))
        .send_checked()
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    answer.body().to_vec()
}

/// The files of `package`, by their paths.
fn files(package: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(package)).expect("an archive");
    (0..archive.len())
        .map(|place| {
            let mut file = archive.by_index(place).expect("a file");
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).expect("the file is read");
            (file.name().expect("a name").into_owned(), bytes)
        })
        .collect()
}

/// How many QTI documents `files`, of a package, holds, once they and its
/// manifest are valid against their XSDs. One run validates them all, since
/// each reads the XSD anew.
fn validated(files: &BTreeMap<String, Vec<u8>>) -> usize {
    let name = format!("provatia-test-package-{}", Uuid::now_v7().simple());
    let directory = std::env::temp_dir().join(name);
    for (path, bytes) in files {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().expect("a directory")).expect("it is made");
        fs::write(path, bytes).expect("the file is written");
    }
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/validate-documents.sh"
    );
    let checked = Command::new(script)
        .arg(&directory)
        .output()
        .expect("the script runs");
    fs::remove_dir_all(&directory).expect("the files are removed");
    let report = String::from_utf8_lossy(&checked.stderr);
    assert!(checked.status.success(), "{report}");
    let of_xml = |path: &&String| {
        Path::new(path)
            .extension()
            .is_some_and(|name| name == "xml")
    };
    files.keys().filter(of_xml).count() - 1
}

/// The features that the kernel finds in each content object of the item
/// bank that `session` reads, by its kind and its QTI identifier.
async fn features(
    instance: &Instance,
    session: &str,
    credential: &IssuedCredential,
) -> BTreeMap<(String, String), Vec<String>> {
    let kernel = kernel(credential);
    let mut features = BTreeMap::new();
    let listed = read(instance, session, "/v1/content?limit=100").await;
    assert!(listed["next_cursor"].is_null(), "one page holds them all");
    for content in listed["data"].as_array().expect("the content") {
        let text = |name: &str| content[name].as_str().expect("a text").to_owned();
        let kind = match text("kind").as_str() {
            "test" => ContentKind::Test,
            "section" => ContentKind::Section,
            "item" => ContentKind::Item,
            "stimulus" => ContentKind::Stimulus,
            other => panic!("content of the kind {other}"),
        };
        let described = kernel
            .describe_content_version(kind, &ResourceId::from(text("id")), 1)
            .await
            .expect("a description");
        features.insert((text("kind"), text("qti_identifier")), described.features);
    }
    features
}

/// platform/item-bank#Essay written here
#[tokio::test]
async fn a_test_of_each_advanced_feature_is_exported_valid_and_imported_the_same() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let questions = questions(&instance, &session).await;
    let test = assembled(&instance, &session, &questions).await;
    let written = features(&instance, &session, &credential).await;
    let found: BTreeSet<&str> = written.values().flatten().map(String::as_str).collect();
    let missing: Vec<_> = FEATURES
        .iter()
        .filter(|name| !found.contains(**name))
        .collect();
    assert!(missing.is_empty(), "{missing:?} are not among {found:?}");

    let package = exported(&instance, &session, &test["id"]).await;

    let held = files(&package);
    let documents = validated(&held);
    assert_eq!(
        documents,
        questions.len() + 3,
        "with the test, the set, and the passage"
    );
    let manifest = String::from_utf8_lossy(&held["imsmanifest.xml"]).into_owned();
    let essay = manifest
        .split("<resource ")
        .find(|resource| resource.contains("extendedTextInteraction"))
        .expect("the essay's resource");
    for stated in [("scoringMode", "human"), ("composite", "false")] {
        let (name, value) = stated;
        assert!(
            essay.contains(&format!("{name}>{value}</")),
            "{name}: {essay}"
        );
    }

    let (elsewhere, stranger, other) = signed_in(&[Role::Author]).await;
    let imported = elsewhere
        .with_session(Method::POST, "/v1/packages", &stranger)
        .header(CONTENT_TYPE, "application/zip")
        .body(package)
        .send_checked()
        .await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    assert_eq!(features(&elsewhere, &stranger, &other).await, written);
    let tests = read(&elsewhere, &stranger, "/v1/content?kind=test").await;
    let again = files(&exported(&elsewhere, &stranger, &tests["data"][0]["id"]).await);
    assert_eq!(
        again.keys().collect::<Vec<_>>(),
        held.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in &held {
        assert!(again[path] == *bytes, "{path} differs");
    }
}
