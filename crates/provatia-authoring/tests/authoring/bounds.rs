//! The most that a question may state of a thing: so much is taken, and one
//! more is refused at its member.

use serde_json::{Value, json};

use crate::refused::{assert_refused, of_kind, options, request};
use crate::support::stated_question;

/// The most of a thing, the request that states so many of it, and the
/// members at which one more is refused.
type Bound = (usize, fn(usize) -> Value, &'static [&'static str]);

async fn assert_bounds(bounds: &[Bound]) {
    for (most, stating, expected) in bounds {
        let taken = stated_question(&stating(*most)).await;
        assert!(taken.is_ok(), "{most} at {expected:?}: {taken:?}");
        assert_refused(&[(stating(most + 1), *expected)]).await;
    }
}

/// What `stating` states of each number below `count`.
fn each(count: usize, stating: fn(usize) -> Value) -> Vec<Value> {
    (0..count).map(stating).collect()
}

/// A text of `count` words, each in a `span` whose `attribute` is `w0`, `w1`,
/// and so on.
fn words(count: usize, attribute: &str) -> String {
    let words = (0..count).map(|at| format!("<span {attribute}=\"w{at}\">Mars</span> "));
    format!("<p>{}</p>", words.collect::<String>())
}

/// A question that is answered on a map with `places`, of which the first is
/// right.
fn on_a_map(places: &[Value]) -> Value {
    let map = json!({ "file": "map.png", "description": "A map", "width": 100, "height": 40 });
    let members = json!({ "picture": map, "places": places, "right": ["P0"] });
    of_kind("places", &members)
}

/// The place `at` of a map, an outline.
fn place(at: usize, name: &str, corners: usize) -> Value {
    let corners = each(corners, |at| json!([at, at % 2]));
    json!({ "id": format!("P{at}"), "name": name, "shape": "outline", "corners": corners })
}

/// The part `at` of a question.
fn part(at: usize) -> Value {
    json!({
        "id": format!("p{at}"), "kind": "typed", "text": "<p>What?</p>",
        "answer": "text", "accepted": ["Mars"],
    })
}

#[tokio::test]
async fn as_many_answers_as_a_question_may_state_are_taken_and_one_more_is_refused() {
    let bounds: [Bound; 13] = [
        (
            20,
            |most| request(&json!({ "options": options(most), "right": "O0" })),
            &["/options"],
        ),
        (
            200,
            |most| {
                let choose = json!({ "greatest": 1, "text": "a".repeat(most) });
                let members = json!({ "options": options(2), "right": ["O0"], "choose": choose });
                of_kind("several_answers", &members)
            },
            &["/choose/text"],
        ),
        (
            5,
            |most| {
                let statement = json!({ "id": "S", "text": "It is red.", "right": ["O0"] });
                let members = json!({ "columns": options(most), "statements": [statement] });
                of_kind("statements", &members)
            },
            &["/columns"],
        ),
        (
            200,
            |most| {
                let members = json!({ "answer": "text", "accepted": ["a".repeat(most)] });
                of_kind("typed", &members)
            },
            &["/accepted/0"],
        ),
        (
            30,
            |most| {
                let number = format!("0.{}", "1".repeat(most - 2));
                of_kind(
                    "typed",
                    &json!({ "answer": "number", "accepted": [number] }),
                )
            },
            &["/accepted/0"],
        ),
        (
            15,
            |most| {
                let members = json!({ "answer": "number", "accepted": ["1".repeat(most)] });
                of_kind("typed", &members)
            },
            &["/accepted/0"],
        ),
        (
            600,
            |most| {
                let members = json!({ "prepare_seconds": most, "speak_seconds": most });
                of_kind("spoken", &members)
            },
            &["/prepare_seconds", "/speak_seconds"],
        ),
        (
            50,
            |most| {
                let members = json!({ "text": words(most, "id"), "right": ["w0"] });
                of_kind("words", &members)
            },
            &["/text"],
        ),
        (
            40,
            |most| {
                let members = json!({
                    "filled": "from_bank", "text": "<p>Mars is <span id=\"g1\"/>.</p>",
                    "bank": options(most), "gaps": [{ "id": "g1", "right": "O0" }],
                });
                of_kind("gaps", &members)
            },
            &["/bank"],
        ),
        (
            50,
            |most| on_a_map(&each(most, |at| place(at, "Java", 3))),
            &["/places"],
        ),
        (
            200,
            |most| on_a_map(&[place(0, &"a".repeat(most), 3)]),
            &["/places/0/name"],
        ),
        (
            100,
            |most| on_a_map(&[place(0, "Java", most)]),
            &["/places/0/corners"],
        ),
        (
            20,
            |most| of_kind("parts", &json!({ "parts": each(most, part) })),
            &["/parts"],
        ),
    ];
    assert_bounds(&bounds).await;
}

#[tokio::test]
async fn as_much_as_a_question_may_state_beside_its_answers_is_taken_and_no_more() {
    let bounds: [Bound; 5] = [
        (
            200,
            |most| request(&json!({ "title": "a".repeat(most) })),
            &["/title"],
        ),
        (
            999,
            |most| request(&json!({ "questions": most })),
            &["/questions"],
        ),
        (
            20,
            |most| {
                let kept = each(most, |at| json!(format!("data-a{at}=1")));
                request(&json!({ "look": { "kept": kept } }))
            },
            &["/look/kept"],
        ),
        (
            50,
            |most| {
                let help = |at| json!({ "id": format!("w{at}"), "explanation": "<p>A planet</p>" });
                let text = words(most, "data-catalog-idref");
                request(&json!({ "text": text, "help": each(most, help) }))
            },
            &["/help"],
        ),
        (
            20,
            |most| {
                let red = |at| json!({ "language": format!("en-x-{at}"), "text": "<p>Red</p>" });
                let help = json!({ "id": "w0", "translations": each(most, red) });
                let text = words(1, "data-catalog-idref");
                request(&json!({ "text": text, "help": [help] }))
            },
            &["/help/0/translations"],
        ),
    ];
    assert_bounds(&bounds).await;
}
