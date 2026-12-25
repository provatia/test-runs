//! Everything that a test, a question set, a question, a passage, and an
//! examination may state: kept as it was sent when they are created and when
//! they are changed.

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::{imported_items, structure_of};
use crate::help_and_videos::{CAPTIONS, VIDEO, helped};
use crate::instance::Instance;
use crate::pass_marks::scored_package;
use crate::question_files::{place, store};
use crate::support::questions_of_each_kind::question;
use crate::support::{
    examination_members, import_package, open_window, package_of, read, send, signed_in,
};

/// The members of `stated`, at any depth, that `held` holds otherwise or
/// lacks, by their pointers.
pub(crate) fn lost(stated: &Value, held: &Value, at: &str) -> Vec<String> {
    match (stated, held) {
        (Value::Object(stated), Value::Object(held)) => stated
            .iter()
            .flat_map(|(name, stated)| {
                let held = held.get(name).unwrap_or(&Value::Null);
                lost(stated, held, &format!("{at}/{name}"))
            })
            .collect(),
        (Value::Array(stated), Value::Array(held)) if stated.len() == held.len() => stated
            .iter()
            .zip(held)
            .enumerate()
            .flat_map(|(place, (stated, held))| lost(stated, held, &format!("{at}/{place}")))
            .collect(),
        (Value::Number(stated), Value::Number(held)) if stated.as_f64() == held.as_f64() => {
            Vec::new()
        }
        _ if stated == held => Vec::new(),
        _ => vec![format!("{at} is {held}, not {stated}")],
    }
}

/// Creates `stated` in the collection `collection`, changes it to the same
/// through its versions, and fails unless each answer that has a member
/// `name`, and that member of what is then read at `held` below its path,
/// holds all of it. The change of a question or a passage names the version it
/// follows.
async fn keeps(
    (instance, session): (&Instance, &str),
    collection: &str,
    stated: &Value,
    name: &str,
    held: &str,
) -> Value {
    let members = stated_members(stated);
    let answered = |answer: &Value| {
        let held = answer.get(name);
        held.map_or_else(Vec::new, |held| lost(&members, held, ""))
    };
    let created = send(
        instance,
        session,
        (Method::POST, collection),
        Some(stated),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(answered(&created), Vec::<String>::new());
    let path = format!("{collection}/{}", id_of(&created));
    let mut change = members.clone();
    if ["/v1/questions", "/v1/passages"].contains(&collection) {
        change["version"] = json!(1);
    }
    let changed = send(
        instance,
        session,
        (Method::POST, &format!("{path}/versions")),
        Some(&change),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(answered(&changed), Vec::<String>::new());
    let read = read(instance, session, &format!("{path}{held}")).await;
    assert_eq!(lost(&members, &read[name], ""), Vec::<String>::new());
    created
}

/// The identifier of `created`.
pub(crate) fn id_of(created: &Value) -> &str {
    created["id"].as_str().expect("an identifier")
}

/// `stated` without the root it is stored in, which is no member of what is
/// stored.
fn stated_members(stated: &Value) -> Value {
    let mut members = stated.clone();
    members.as_object_mut().expect("an object").remove("root");
    members
}

/// The first version of `item`, as a list of items names it.
fn numbered(item: &String) -> Value {
    json!({ "item": item, "version": 1 })
}

/// A test that states every member an assembly has, of `items`, four of
/// them, and the question set `set`.
fn whole_assembly(items: &[String], set: &str) -> Value {
    let rules = json!({
        "tries": 2,
        "may_skip": false,
        "may_be_incomplete": false,
        "may_comment": true,
        "may_read_again": false,
        "may_read_explanations": true,
        "may_read_solutions": false,
    });
    json!({
        "title": "Planets and moons",
        "navigation_mode": "linear",
        "explanations_shown": "after_each_item",
        "time_limit_seconds": 5400,
        "least_time_seconds": 60,
        "instructions": "<p>Work &amp; think.</p>",
        "score_scale": "points",
        "pass_score": 2,
        "pass_label": "Passed",
        "scores_shown": { "total_label": "Total", "each": "topic", "without_topic_label": "Other" },
        "parts": [{
            "title": "Astronomy",
            "qti_identifier": "ASTRONOMY",
            "rules": rules,
            "sections": [
                {
                    "title": "Planets",
                    "qti_identifier": "PLANETS",
                    "time_limit_seconds": 1800,
                    "rules": rules,
                    "instructions": "<p>Choose a planet.</p>",
                    "pass_score": 1,
                    "shuffle": true,
                    "select": 3,
                    "items": items.iter().map(numbered).collect::<Vec<_>>(),
                },
                {
                    "question_set": set,
                    "version": 1,
                    "qti_identifier": "MOONS",
                    "pass_score": 1,
                },
            ],
        }],
    })
}

#[tokio::test]
async fn a_test_and_a_question_set_keep_everything_they_state() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A"); 8])).await;
    let set = json!({
        "title": "Moons",
        "instructions": "<p>Look at the picture.</p>",
        "shuffle": true,
        "select": 2,
        "items": items[4..].iter().map(numbered).collect::<Vec<_>>(),
    });
    let set = keeps(
        (&instance, &session),
        "/v1/question-sets",
        &set,
        "question_set",
        "",
    )
    .await;

    let assembly = whole_assembly(&items[..4], id_of(&set));
    let test = keeps(
        (&instance, &session),
        "/v1/tests",
        &assembly,
        "assembly",
        "/assembly",
    )
    .await;
    let structure = structure_of(&instance, &session, id_of(&test)).await;
    assert_eq!(
        [
            &structure["time_limits"],
            &structure["parts"][0]["sections"][0]["time_limits"],
        ],
        [
            &json!({ "minimum_seconds": 60.0, "maximum_seconds": 5400.0 }),
            &json!({ "maximum_seconds": 1800.0 }),
        ]
    );
}

#[tokio::test]
async fn a_question_and_a_passage_keep_everything_they_state() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let video = place(&store(&instance, &session, "", VIDEO, "video").await);
    let query = format!("?root={}", video.0);
    let (_, captions) = place(&store(&instance, &session, &query, CAPTIONS, "captions").await);
    let wav = b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0";
    let (_, sound) = place(&store(&instance, &session, &query, wav, "sound").await);
    let heard = |mut held: Value| {
        let text = held["text"].as_str().expect("a text").to_owned();
        held["text"] = json!(format!(r#"{text}<audio src="{sound}"/>"#));
        held["sounds"] = json!([{ "file": sound, "transcript": "<p>Mars is red.</p>" }]);
        held
    };

    let mut whole = heard(helped(&video, &captions));
    whole["title"] = json!("What an orbit is");
    whole["instructions"] = json!("<p>Listen first.</p>");
    whole["explanation"] = json!("<p>A path around a star.</p>");
    whole["options"][0]["points"] = json!(2);
    whole["options"][1]["points"] = json!(0.5);
    whole["look"] =
        json!({ "labels": "numbers", "columns": 2, "kept": ["qti-input-control-hidden"] });
    whole["sounds"][0]["plays"] = json!(2);
    whole["sounds"][0]["starts_by_itself"] = json!(true);
    whole["sounds"][0]["repeats_by_itself"] = json!(true);
    let options = json!([{ "id": "A", "text": "Phobos" }, { "id": "B", "text": "Deimos" }, { "id": "C", "text": "Io" }]);
    let several = json!({
        "options": options,
        "right": ["A", "B"],
        "choose": { "least": 1, "greatest": 2, "text": "One or two moons." },
    });
    let essay = json!({ "guide": "<p>Names both.</p>", "look": { "lines": 12 } });
    let gap = r#"<p>Mars has <span id="g1"/> moons.</p>"#;
    let parts = json!({
        "parts": [
            {
                "id": "p1",
                "kind": "one_answer",
                "text": "<p>Which is larger?</p>",
                "options": options,
                "right": "A",
                "points": 2,
                "look": { "columns": 3, "kept": ["qti-input-control-hidden"] },
            },
            {
                "id": "p2",
                "kind": "typed",
                "text": "<p>How many are there?</p>",
                "answer": "number",
                "accepted": ["2"],
                "look": { "width": 5 },
            },
            {
                "id": "p3",
                "kind": "gaps",
                "text": gap,
                "filled": "from_bank",
                "bank": [{ "id": "two", "text": "two" }, { "id": "ten", "text": "ten" }],
                "gaps": [{ "id": "g1", "right": "two" }],
                "look": { "words_side": "right" },
            },
        ],
    });
    for stated in [
        whole.clone(),
        question("several_answers", &several),
        question("essay", &essay),
        question("parts", &parts),
    ] {
        keeps(
            (&instance, &session),
            "/v1/questions",
            &stated,
            "question",
            "",
        )
        .await;
    }

    let mut passage = heard(json!({
        "root": video.0,
        "title": "Orbits",
        "language": "en",
        "text": whole["text"].as_str().expect("a text").split("<audio").next(),
    }));
    passage["videos"] = whole["videos"].clone();
    passage["help"] = whole["help"].clone();
    keeps(
        (&instance, &session),
        "/v1/passages",
        &passage,
        "passage",
        "",
    )
    .await;
}

/// The files of a package of a test of one item, which declares a context
/// variable of each cardinality.
fn context_package() -> Vec<(String, Vec<u8>)> {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="context-reader" title="Context" adaptive="false" time-dependent="false">
  <qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>
  <qti-context-declaration identifier="TOOLS" cardinality="multiple" base-type="string"/>
  <qti-context-declaration identifier="SCHOOL" cardinality="record"/>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-item-body>
    <p>Which planet is red? <qti-text-entry-interaction response-identifier="RESPONSE"/></p>
  </qti-item-body>
</qti-assessment-item>"#;
    package_of(
        "context",
        &[("items/context.xml".to_owned(), item.to_owned())],
    )
}

#[tokio::test]
async fn an_examination_keeps_everything_it_states() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let imported = import_package(&instance, &session, &context_package()).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let imported: Value = imported.json();
    let test = imported["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .find(|content| content["kind"] == "test")
        .expect("a test");
    let mut stated = examination_members(test, &open_window());
    let first = json!({
        "answers_final_when_chosen": true,
        "break_minutes": 20,
        "device_check": "sound",
        "end_waits_for_answers": true,
        "exposure_limit_percent": 40,
        "offered_needs": [{ "support": "high-contrast" }],
        "time_warning_minutes": 10,
        "safe_exam_browser": true,
        "browser_exam_keys": ["ab".repeat(32)],
        "start_code_minutes": 5,
        "context_values": {
            "COHORT": { "base": { "string": "B2" } },
            "TOOLS": { "list": { "string": ["ruler", "atlas"] } },
            "SCHOOL": { "record": [
                { "name": "city", "base": { "string": "Bandung" } },
                { "name": "level", "base": { "integer": 3 } },
            ] },
        },
    });
    for (name, value) in first.as_object().expect("the members") {
        stated[name] = value.clone();
    }
    let request = (Method::POST, "/v1/examinations");
    let created = send(
        &instance,
        &session,
        request,
        Some(&stated),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(lost(&stated, &created, ""), Vec::<String>::new());

    let path = format!("/v1/examinations/{}", id_of(&created));
    let restated = json!({
        "answers_final_when_chosen": false,
        "break_minutes": 0,
        "device_check": "sound_and_microphone",
        "end_waits_for_answers": false,
        "exposure_limit_percent": 60,
        "offered_needs": [{ "support": "captions" }],
        "time_warning_minutes": 3,
        "safe_exam_browser": false,
        "context_values": {
            "SCHOOL": { "record": [{ "name": "city", "base": { "string": "Medan" } }] },
            "TOOLS": { "list": { "string": ["atlas"] } },
        },
    });
    let changed = instance.patch(&path, &session, &restated).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let changed: Value = changed.json();
    assert_eq!(lost(&restated, &changed, ""), Vec::<String>::new());
    let held = read(&instance, &session, &path).await;
    assert_eq!(lost(&changed, &held, ""), Vec::<String>::new());
}
