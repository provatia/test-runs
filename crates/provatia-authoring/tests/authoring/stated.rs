//! Questions and passages stated in JSON, as the API writes them, and read
//! from it.

use std::fmt::Debug;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use provatia_api::InvalidField;
use provatia_authoring::questions::Answers;
use provatia_authoring::questions::gaps::{Filled, TypedGap};
use provatia_authoring::questions::typed::Accepted;
use serde::Serialize;
use serde_json::{Value, json};

use crate::any::{any_passage, any_question};
use crate::refused::of_kind;
use crate::scoring::{assert_scores, text};
use crate::support::{stated_passage, stated_question};

/// The questions, or passages, drawn, among them several of each kind.
const DRAWN: usize = 256;

/// Whether `body` states its language, and what stands for each sound and
/// video, which only an imported document may lack.
fn is_whole(body: &Value) -> bool {
    let texts = body.to_string();
    let sound = &body["sounds"][0];
    let video = &body["videos"][0];
    body["language"].is_string()
        && (!texts.contains("<audio")
            || sound["transcript"].is_string()
            || sound["tests_listening"] == true)
        && (!texts.contains("<video")
            || video["captions"].is_object()
            || video["says_nothing"] == true)
}

/// Fails unless each value drawn from `any` is read by `read` from the JSON
/// that states it as it was, or refused where that is not whole.
async fn assert_read<T: Debug + PartialEq + Serialize>(
    any: impl Strategy<Value = T>,
    read: impl AsyncFn(&Value) -> Result<T, Vec<InvalidField>>,
) {
    let mut runner = TestRunner::default();
    let mut read_again = 0;
    for _ in 0..DRAWN {
        let drawn = any.new_tree(&mut runner).expect("a value").current();
        let body = serde_json::to_value(&drawn).expect("JSON");
        let read = read(&body).await;
        if is_whole(&body) {
            assert_eq!(read, Ok(drawn), "{body}");
            read_again += 1;
        } else {
            assert!(read.is_err(), "{body}");
        }
    }
    assert!(read_again > DRAWN / 8, "{read_again} of {DRAWN} were read");
}

/// platform/questions#Question read as it was written
#[tokio::test]
async fn a_question_is_read_from_the_json_that_states_it() {
    // A request states the passage by its identifier, beside the question.
    let without_passage = any_question().prop_map(|mut question| {
        question.common.passage = None;
        question
    });
    assert_read(without_passage, stated_question).await;
}

#[tokio::test]
async fn a_passage_is_read_from_the_json_that_states_it() {
    assert_read(any_passage(), stated_passage).await;
}

/// The texts that `answers`, typed, accept.
fn accepted(answers: &Answers) -> &Accepted {
    match answers {
        Answers::Typed(typed) => &typed.accepted,
        Answers::Gaps(gaps) => match &gaps.filled {
            Filled::Typed { gaps, .. } => {
                let [TypedGap { accepted, .. }] = gaps.as_slice() else {
                    panic!("one gap: {gaps:?}");
                };
                accepted
            }
            filled => panic!("typed: {filled:?}"),
        },
        Answers::Parts(parts) => accepted(&parts.parts[1].answers),
        answers => panic!("typed: {answers:?}"),
    }
}

/// platform/questions#Accepted text with a space after it
#[tokio::test]
async fn an_accepted_text_is_kept_without_the_white_space_around_it() {
    let texts = json!(["Olympus Mons ", "\u{a0}Mons Olympus"]);
    let answer = json!({ "answer": "text", "accepted": texts });
    let with = |members: Value| {
        let mut stated = answer.clone();
        let object = stated.as_object_mut().expect("an object");
        object.extend(members.as_object().expect("an object").clone());
        stated
    };
    let part = |id: &str| with(json!({ "id": id, "kind": "typed", "text": "<p>What?</p>" }));
    for body in [
        of_kind("typed", &answer),
        of_kind("parts", &json!({ "parts": [part("p1"), part("p2")] })),
        of_kind(
            "gaps",
            &json!({
                "filled": "typed",
                "text": "<p>It is <span id=\"g1\"/>.</p>",
                "gaps": [with(json!({ "id": "g1" }))],
            }),
        ),
    ] {
        let question = stated_question(&body).await.expect("a question");
        let texts = ["Olympus Mons", "Mons Olympus"].map(str::to_owned);
        assert_eq!(accepted(&question.answers), &Accepted::Text(texts.to_vec()));
    }
}

/// platform/questions#Apostrophe of a word processor
#[tokio::test]
async fn a_text_is_accepted_with_either_form_of_its_apostrophe() {
    let stated = async |texts: &[&str]| {
        let answer = json!({ "answer": "text", "accepted": texts });
        let question = stated_question(&of_kind("typed", &answer)).await;
        question.expect("a question")
    };
    let cases: [(&[&str], &[&str]); 6] = [
        (&["Al-Qur’an"], &["Al-Qur’an", "Al-Qur'an"]),
        (&["Isra' Mi'raj"], &["Isra' Mi'raj", "Isra’ Mi’raj"]),
        (
            &["Isra’ Mi'raj"],
            &["Isra’ Mi'raj", "Isra' Mi'raj", "Isra’ Mi’raj"],
        ),
        (&["‘Isya’", "Isya"], &["‘Isya’", "Isya", "'Isya'"]),
        (&["don't", "DON’T"], &["don't", "DON’T"]),
        (&["Mars", "mars bar"], &["Mars", "mars bar"]),
    ];
    for (texts, both) in cases {
        let question = stated(texts).await;
        let Accepted::Text(all) = accepted(&question.answers) else {
            panic!("a text: {question:?}");
        };
        assert_eq!(all, both);
        // What the platform gives makes no difference when it is sent back.
        assert_eq!(stated(both).await, question);
        for typed in both {
            assert_scores(&question, &[(text(typed), 1.0)]);
        }
    }
    let full: Vec<_> = (1..=20).map(|number| format!("{number}'s")).collect();
    let full: Vec<_> = full.iter().map(String::as_str).collect();
    let of_nineteen = stated(&full[..19]).await;
    let of_twenty = stated(&full).await;
    let [Accepted::Text(nineteen), Accepted::Text(twenty)] =
        [&of_nineteen, &of_twenty].map(|question| accepted(&question.answers))
    else {
        panic!("texts");
    };
    assert_eq!(nineteen[18..], ["19's", "1’s"]);
    assert_eq!(*twenty, full);
}

/// platform/questions#Second of two videos described first
#[tokio::test]
async fn what_stands_for_sounds_and_videos_is_stated_in_any_order() {
    let part = |id: &str| {
        json!({
            "id": id,
            "text": format!(r#"<audio src="{id}.mp3"/><video src="{id}.mp4"/><p>Which?</p>"#),
            "kind": "typed",
            "answer": "text",
            "accepted": ["Mars"],
        })
    };
    let sound = |file: &str| json!({ "file": file, "transcript": format!("<p>{file}</p>") });
    let sounds = ["p1.mp3", "p2.mp3"].map(sound);
    let silent = |file: &str| json!({ "file": file, "says_nothing": true });
    let videos = ["p1.mp4", "p2.mp4", "why.mp4"].map(silent);
    let mut body = of_kind(
        "parts",
        &json!({
            "parts": [part("p1"), part("p2")],
            "explanation": r#"<video src="why.mp4"/><p>It is red.</p>"#,
            "sounds": sounds,
            "videos": videos,
        }),
    );
    let in_order = stated_question(&body).await.expect("a question");
    for name in ["sounds", "videos"] {
        body[name].as_array_mut().expect("entries").reverse();
    }
    assert_eq!(stated_question(&body).await, Ok(in_order));
}
