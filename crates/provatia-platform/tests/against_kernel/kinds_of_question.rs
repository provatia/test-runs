//! Questions of each kind, from the request that states them to what
//! candidates, markers, and a review are shown of them.

use std::time::Duration;

use provatia_kernel_testing::{IssuedCredential, move_to_item, upload_as_candidate};
use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::changed_questions::{change, document};
use crate::instance::Instance;
use crate::passages::test_of_questions;
use crate::question_files::{MARS, place, store};
use crate::questions::create;
use crate::release_at_completion::{read_results, read_review, started};
use crate::support::questions_of_each_kind::{EXPLANATION, GUIDE, kinds, marked_kinds, question};
use crate::support::{
    PreviewAttempt, Published, end, examination_of, open_window, publish, respond, respond_to_each,
    signed_in, within,
};

/// `questions`, each created with `session`.
pub(crate) async fn stored(instance: &Instance, session: &str, questions: &[Value]) -> Vec<Value> {
    let mut stored = Vec::new();
    for (number, question) in questions.iter().enumerate() {
        let answer = create(instance, session, question, &format!("question-{number}")).await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        stored.push(answer.json());
    }
    stored
}

/// An examination that `members` state, of a test of `questions` stored, and
/// the entry token, the candidate session token, and the attempt of its one
/// candidate.
pub(crate) async fn examined(
    (instance, session, credential): (Instance, String, IssuedCredential),
    questions: &[Value],
    members: &Value,
) -> (Published, (String, String, String)) {
    let test = test_of_questions(&instance, &session, questions).await;
    let examination = examination_of(&instance, &session, (&test, 1), members).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let candidate = started(&published, 0).await;
    (published, candidate)
}

/// platform/questions#Question read as it was written
#[tokio::test]
async fn a_question_of_each_kind_stored_unchanged_is_the_same_document() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let picture = place(&store(&instance, &session, "", MARS, "picture").await);
    let kinds = kinds(&picture);
    let mut questions: Vec<Value> = kinds.into_iter().map(|(question, ..)| question).collect();
    questions.extend(marked_kinds());
    for question in stored(&instance, &session, &questions).await {
        let answer = change(
            &instance,
            &session,
            (&question["id"], 1),
            &question["question"],
            question["id"].as_str().expect("an identifier"),
        )
        .await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        assert_eq!(answer.json::<Value>()["question"], question["question"]);
        assert_eq!(
            document(&credential, &question, 1).await,
            document(&credential, &question, 2).await
        );
    }
}

/// platform/questions#Explanation after the test
/// platform/results#Answers to the gaps of a text
/// platform/results#Options without letters
#[tokio::test]
async fn questions_score_their_points_are_explained_in_the_review_and_exported_with_the_answers() {
    let signed_in = signed_in(&[Role::Author, Role::Administrator]).await;
    let picture = place(&store(&signed_in.0, &signed_in.1, "", MARS, "picture").await);
    let kinds = kinds(&picture);
    let questions: Vec<Value> = kinds
        .iter()
        .map(|(question, ..)| question.clone())
        .collect();
    let questions = stored(&signed_in.0, &signed_in.1, &questions).await;
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!("score_responses_and_solutions");
    members["solutions_shown"] = json!("at_completion");
    let (published, (entry, token, attempt)) = examined(signed_in, &questions, &members).await;

    for (index, (_, responses, _)) in kinds.iter().enumerate() {
        let key = format!("I{}", index + 1);
        respond_to_each(&token, &attempt, &key, responses).await;
        let shown = move_to_item(&token, &attempt, &key).await.to_string();
        assert!(!shown.contains(EXPLANATION), "{shown}");
    }
    end(&token, &attempt).await;
    let results = read_results(&published, &entry).await;
    let greatest: f64 = kinds.iter().map(|(.., points)| points).sum();
    assert_eq!(
        results["results"][0]["outcomes"][0]["value"]["base"]["float"], greatest,
        "{results}"
    );
    let review = read_review(&published, &entry, &attempt).await;
    let items = review["items"].as_array().expect("the items");
    assert_eq!(items.len(), kinds.len());
    for item in items {
        assert!(item.to_string().contains(EXPLANATION), "{item}");
    }

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let path = format!("/v1/examinations/{}/results/answers", published.examination);
    let exported = published.instance.get(&path, &published.session).await;
    assert_eq!(
        exported.columns(["answer", "right_answer"]),
        [
            ["Mars"; 2],
            ["Mars, The red planet"; 2],
            ["1 True, 2 False"; 2],
            ["1 Jakarta, 2 Tokyo, 2 Kyoto"; 2],
            ["3,50", "3.5"],
            ["olympus mons", "Olympus Mons"],
            ["is; has"; 2],
            ["1 is, 2 has"; 2],
            ["IS; owns", "is; has"],
            ["are"; 2],
            ["North, South"; 2],
            ["North Ice, West B"; 2],
            ["are; 2"; 2],
        ]
    );

    let path = format!("/v1/attempts/{attempt}/result");
    let result = published.instance.read(&path, &published.session).await;
    let items = result["items"].as_array().expect("the items");
    let chosen: Vec<&Value> = items.iter().map(|item| &item["chosen_labels"]).collect();
    assert_eq!(
        json!(chosen),
        json!([
            ["Mars"],
            ["Mars", "The red planet"],
            ["1 True", "2 False"],
            ["1 Jakarta", "2 Tokyo", "2 Kyoto"],
            null,
            null,
            null,
            ["1 is", "2 has"],
            null,
            ["are"],
            ["North", "South"],
            ["North Ice", "West B"],
            null,
        ])
    );
    for item in items {
        assert_eq!(item["chosen_labels"], item["correct_labels"], "{item}");
    }
}

/// platform/questions#Guide for markers
/// platform/questions#Essay
#[tokio::test]
async fn a_marker_reads_the_guide_and_hears_the_recording_and_the_candidate_reads_no_guide() {
    const RECORDING: &[u8] = &[0x1a; 4_000];
    let signed_in = signed_in(&[Role::Author, Role::Invigilator]).await;
    let questions = stored(&signed_in.0, &signed_in.1, &marked_kinds()).await;
    let (published, (_, token, attempt)) = examined(signed_in, &questions, &open_window()).await;

    let essay = json!({ "base": { "string": "Iron oxide." } });
    respond(&token, &attempt, "I1", &essay).await;
    let shown = move_to_item(&token, &attempt, "I1").await;
    let speaking = move_to_item(&token, &attempt, "I2").await;
    for shown in [&shown, &speaking] {
        assert!(!shown.to_string().contains(GUIDE), "{shown}");
    }
    upload_as_candidate(
        &token,
        &attempt,
        ("I2", &speaking["revision"], "RESPONSE"),
        ("recording.webm", "audio/webm", RECORDING.to_vec()),
    )
    .await;
    end(&token, &attempt).await;
    within(Duration::from_secs(30), async || {
        published.responses().await == 2
    })
    .await;

    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    for (item, above, greatest) in [("I1", 11, 10), ("I2", 6, 5)] {
        let reserved: Value = published.take_item(&marker, item).await.json();
        assert!(reserved.to_string().contains(GUIDE), "{reserved}");
        let response = reserved["id"].as_str().expect("an identifier");
        let recorded = &reserved["responses"]["RESPONSE"]["base"]["file"];
        if item == "I2" {
            let file = recorded["id"].as_str().expect("the recording");
            let path = format!("/v1/responses/{response}/files/{file}");
            let heard = published.instance.get(&path, &marker).await;
            assert_eq!(heard.body(), RECORDING);
        }
        let refused = published
            .mark(&marker, response, &json!({ "SCORE": above }))
            .await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let scored = published
            .mark(&marker, response, &json!({ "SCORE": greatest }))
            .await;
        assert_eq!(scored.status(), StatusCode::CREATED, "{}", scored.text());
    }
}

/// platform/questions#Formula
/// platform/questions#Question that tests listening
/// platform/questions#Sound heard twice
#[tokio::test]
async fn a_text_shows_its_formula_its_picture_and_its_sound_as_it_states() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let (root, picture) = place(&store(&instance, &session, "", MARS, "picture").await);
    let wav = b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0";
    let query = format!("?root={root}");
    let (_, sound) = place(&store(&instance, &session, &query, wav, "sound").await);
    let formula = r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math>"#;
    let mut listened = question("typed", &json!({ "answer": "number", "accepted": ["4"] }));
    listened["root"] = json!(root);
    listened["text"] = json!(format!(
        r#"<p>How far is {formula} of it? <img src="{picture}" alt="Mars"/></p><audio src="{sound}"/>"#
    ));
    listened["sounds"] = json!([{ "file": sound, "tests_listening": true, "plays": 2 }]);

    let attempt = PreviewAttempt::of(&instance, &session, &json!({ "question": &listened })).await;
    let shown = attempt.item().await;
    let markup = shown["markup"].as_str().expect("the markup");
    assert!(markup.contains("mfrac"), "{markup}");
    assert!(markup.contains(r#"max-plays="2""#), "{markup}");

    let stored = create(&instance, &session, &listened, "listened").await;
    assert_eq!(stored.status(), StatusCode::CREATED, "{}", stored.text());
    let stored: Value = stored.json();
    assert_eq!(stored["root"], root.as_str());
    let id = stored["id"].as_str().expect("an identifier");
    let held = instance
        .read(&format!("/v1/questions/{id}"), &session)
        .await;
    let sounds = &held["question"]["sounds"];
    assert_eq!(sounds[0]["tests_listening"], true, "{sounds}");
    assert_eq!(sounds[0]["plays"], 2, "{sounds}");

    listened["root"] = json!("rot_00000000000000000000000001");
    let refused = create(&instance, &session, &listened, "elsewhere").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/root");
}

/// The markup that a candidate is shown of the preview of `question`.
async fn previewed(instance: &Instance, session: &str, question: &Value) -> String {
    let attempt = PreviewAttempt::of(instance, session, &json!({ "question": question })).await;
    let shown = attempt.item().await;
    shown["markup"].as_str().expect("the markup").to_owned()
}

/// platform/questions#Quotation in a box
/// platform/questions#Underlined words
/// platform/questions#Instructions read
/// platform/questions#Options in two columns with letters
/// platform/questions#Two of five
#[tokio::test]
async fn a_question_is_shown_with_its_box_its_underlines_its_instructions_and_its_look() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let underlined = |words: &str| format!(r#"<span class="qti-underline">{words}</span>"#);
    let options: Vec<Value> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|id| json!({ "id": id, "text": format!("Moon {}", underlined(id)) }))
        .collect();
    let mut question = question(
        "several_answers",
        &json!({
            "options": options,
            "right": ["A", "B"],
            "choose": { "greatest": 2, "text": "Two moons at most." },
            "look": { "labels": "capital_letters", "columns": 2 },
        }),
    );
    let quotation = r#"<blockquote class="qti-bordered">Mars has two moons.</blockquote>"#;
    let two = underlined("two");
    question["text"] = json!(format!("{quotation}<p>Which {two} are they?</p>"));
    question["instructions"] = json!("<p>Use a pencil and paper for your working.</p>");

    let stored = create(&instance, &session, &question, "boxed").await;
    assert_eq!(stored.status(), StatusCode::CREATED, "{}", stored.text());
    let stored: Value = stored.json();
    for name in ["text", "options", "instructions", "look", "choose"] {
        assert_eq!(stored["question"][name], question[name], "{name}");
    }

    let markup = previewed(&instance, &session, &question).await;
    for shown in [
        r#"class="qti-bordered""#,
        &format!("Which {two} are"),
        &format!("Moon {}", underlined("E")),
        "qti-labels-upper-alpha",
        "qti-choices-stacking-2",
        r#"max-choices="2""#,
        r#"data-max-selections-message="Two moons at most.""#,
    ] {
        assert!(markup.contains(shown), "{shown}: {markup}");
    }
    let instructions = markup.find("Use a pencil").expect("the instructions");
    assert!(instructions < markup.find("<blockquote").expect("the text"));
}
