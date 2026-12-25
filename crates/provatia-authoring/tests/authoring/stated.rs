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
use crate::support::{stated_passage, stated_question};

/// The questions, or passages, drawn, among them several of each kind.
const DRAWN: usize = 256;

/// Fails unless each value drawn from `any` is read by `read` from the JSON
/// that states it as it was, or refused, as a video without captions is,
/// which no author may state.
async fn assert_read<T: Debug + PartialEq + Serialize>(
    any: impl Strategy<Value = T>,
    read: impl AsyncFn(&Value) -> Result<T, Vec<InvalidField>>,
) {
    let mut runner = TestRunner::default();
    let mut read_again = 0;
    for _ in 0..DRAWN {
        let drawn = any.new_tree(&mut runner).expect("a value").current();
        let body = serde_json::to_value(&drawn).expect("JSON");
        match read(&body).await {
            Ok(read) => {
                assert_eq!(read, drawn, "{body}");
                read_again += 1;
            }
            Err(refused) => assert!(!refused.is_empty(), "{body}"),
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
