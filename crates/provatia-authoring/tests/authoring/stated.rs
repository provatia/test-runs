//! Questions and passages stated in JSON, as the API writes them, and read
//! from it.

use std::fmt::Debug;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use provatia_api::InvalidField;
use provatia_authoring::questions::gaps::{Filled, TypedGap};
use provatia_authoring::questions::typed::Accepted;
use provatia_authoring::questions::{Answers, Question};
use serde::Serialize;
use serde_json::{Value, json};

use crate::any::{any_passage, any_question};
use crate::refused::of_kind;
use crate::scoring::{assert_scores, text};
use crate::support::{stated_passage, stated_question};

/// The whole questions, or passages, drawn, among them several of each kind,
/// and as many that are not whole.
const DRAWN: usize = 128;

/// Whether `body` states its language, and what stands for each sound and
/// video, which only an imported document may lack.
pub(crate) fn is_whole(body: &Value) -> bool {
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
/// that states it as it was, where that is whole, and refused where it is not.
async fn assert_read<T: Debug + PartialEq + Serialize>(
    any: impl Strategy<Value = T>,
    read: impl AsyncFn(&Value) -> Result<T, Vec<InvalidField>>,
) {
    let stated = any.prop_map(|drawn| (serde_json::to_value(&drawn).expect("JSON"), drawn));
    let mut runner = TestRunner::default();
    for whole in [true, false] {
        let stated = (&stated).prop_filter("whole, or not", |(body, _)| is_whole(body) == whole);
        for _ in 0..DRAWN {
            let (body, drawn) = stated.new_tree(&mut runner).expect("a value").current();
            let read = read(&body).await;
            if whole {
                assert_eq!(read, Ok(drawn), "{body}");
            } else {
                assert!(read.is_err(), "{body}");
            }
        }
    }
}

/// Questions as a request states them, which names the passage beside them.
pub(crate) fn any_stated_question() -> impl Strategy<Value = Question> {
    any_question().prop_map(|mut question| {
        question.common.passage = None;
        question
    })
}

/// platform/questions#Question read as it was written
#[tokio::test]
async fn a_question_is_read_from_the_json_that_states_it() {
    assert_read(any_stated_question(), stated_question).await;
}

#[tokio::test]
async fn parts_that_share_no_text_are_stated_without_one() {
    let part = |id: &str| {
        json!({
            "id": id, "kind": "typed", "text": "<p>What?</p>",
            "answer": "text", "accepted": ["Mars"],
        })
    };
    let parts = json!({ "text": null, "title": "Mars", "parts": [part("p1"), part("p2")] });
    let question = stated_question(&of_kind("parts", &parts)).await;
    assert!(question.expect("a question").asked.text.is_empty());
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

/// platform/questions#Accepted text with a no-break space
#[tokio::test]
async fn an_accepted_text_is_kept_with_one_plain_space_between_its_words() {
    let texts = json!([
        "Olympus\u{a0}Mons",
        "Mons  \u{2009}Olympus Mons",
        "夏目\u{3000}漱石"
    ]);
    let body = of_kind("typed", &json!({ "answer": "text", "accepted": texts }));
    let question = stated_question(&body).await.expect("a question");
    let kept = ["Olympus Mons", "Mons Olympus Mons", "夏目\u{3000}漱石"].map(str::to_owned);
    assert_eq!(accepted(&question.answers), &Accepted::Text(kept.to_vec()));
    assert_scores(&question, &kept.map(|typed| (text(&typed), 1.0)));
}

/// platform/questions#Apostrophe of a word processor
/// platform/questions#Range of years
#[tokio::test]
async fn a_text_is_accepted_as_a_keyboard_types_its_apostrophes_and_dashes() {
    let stated = async |texts: &[&str]| {
        let answer = json!({ "answer": "text", "accepted": texts });
        let question = stated_question(&of_kind("typed", &answer)).await;
        question.expect("a question")
    };
    let cases: [(&[&str], &[&str]); 12] = [
        (&["Al-Qur’an"], &["Al-Qur’an", "Al-Qur'an"]),
        (&["Isra' Mi'raj"], &["Isra' Mi'raj", "Isra’ Mi’raj"]),
        (
            &["Isra’ Mi'raj"],
            &["Isra’ Mi'raj", "Isra' Mi'raj", "Isra’ Mi’raj"],
        ),
        (&["‘Isya’", "Isya"], &["‘Isya’", "Isya", "'Isya'", "’Isya’"]),
        (&["Ka‘bah"], &["Ka‘bah", "Ka'bah", "Ka’bah"]),
        (&["don't", "DON’T"], &["don't", "DON’T"]),
        (&["Groß's", "GROSS’S"], &["Groß's", "GROSS’S"]),
        (&["Mars", "mars bar"], &["Mars", "mars bar"]),
        (&["1945–1949"], &["1945–1949", "1945-1949"]),
        (&["1945-1949"], &["1945-1949"]),
        (&["1945—1949", "1945-1949"], &["1945—1949", "1945-1949"]),
        (
            &["Qur’an – 1945"],
            &["Qur’an – 1945", "Qur'an - 1945", "Qur’an - 1945"],
        ),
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
