//! What a question and a passage may not state, each refused at its member.

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use crate::stated::{any_stated_question, is_whole};
use crate::support::{stated_passage, stated_question};

/// The whole questions of which each member is broken in turn.
const WHOLE: usize = 24;

/// A question as JSON states it, with the members of `changes` in place of its
/// own, and without those that `changes` holds as `null`.
pub(crate) fn request(changes: &Value) -> Value {
    let mut request = json!({
        "kind": "one_answer",
        "language": "en",
        "text": "<p>Which planet is known as the red planet?</p>",
        "options": [{ "id": "A", "text": "Venus" }, { "id": "B", "text": "Mars" }],
        "right": "B",
    });
    let members = request.as_object_mut().expect("an object");
    for (name, value) in changes.as_object().expect("an object of members") {
        if value.is_null() {
            members.remove(name);
        } else {
            members.insert(name.clone(), value.clone());
        }
    }
    request
}

/// Fails unless the question that each of `cases` states is refused, naming
/// the members beside it in order.
pub(crate) async fn assert_refused(cases: &[(Value, &[&str])]) {
    for (body, expected) in cases {
        let refused = stated_question(body).await.expect_err("a refusal");
        let fields: Vec<&str> = refused.iter().map(|error| &*error.field).collect();
        assert_eq!(fields, *expected, "{body}: {refused:?}");
    }
}

/// The pointer to each value within `value`, which `at` names.
fn pointers(value: &Value, at: &str) -> Vec<String> {
    let within = |name: &str, value| {
        let at = format!("{at}/{name}");
        [vec![at.clone()], pointers(value, &at)].concat()
    };
    match value {
        Value::Object(members) => members
            .iter()
            .flat_map(|(name, value)| within(name, value))
            .collect(),
        Value::Array(entries) => (0..)
            .zip(entries)
            .flat_map(|(index, value)| within(&i32::to_string(&index), value))
            .collect(),
        _ => Vec::new(),
    }
}

/// A number below 0 with a decimal is no value of any member.
#[tokio::test]
async fn a_fault_of_a_member_is_told_at_no_other() {
    let whole = any_stated_question()
        .prop_map(|question| serde_json::to_value(&question).expect("JSON"))
        .prop_filter("a whole question", is_whole);
    let mut runner = TestRunner::default();
    for _ in 0..WHOLE {
        let body = whole.new_tree(&mut runner).expect("a value").current();
        for pointer in pointers(&body, "") {
            let mut broken = body.clone();
            *broken.pointer_mut(&pointer).expect("a member") = json!(-0.5);
            let refused = stated_question(&broken).await.expect_err("a refusal");
            let elsewhere = refused.iter().find(|fault| {
                !fault.field.starts_with(&pointer) && !pointer.starts_with(&fault.field)
            });
            assert_eq!(elsewhere, None, "{pointer} of {body}");
        }
    }
}

/// `count` options, `O0` the first.
pub(crate) fn options(count: usize) -> Vec<Value> {
    (0..count)
        .map(|number| json!({ "id": format!("O{number}"), "text": format!("Planet {number}") }))
        .collect()
}

/// platform/questions#No right option
/// platform/questions#Script in a text
/// platform/questions#Picture alone
/// platform/questions#Two things missing
#[tokio::test]
async fn a_question_out_of_its_bounds_is_refused_naming_each_member() {
    let cases: [(Value, &[&str]); 19] = [
        (json!({ "text": null }), &["/text"]),
        (json!({ "right": null }), &["/right"]),
        (json!({ "right": "C" }), &["/right"]),
        (
            json!({ "text": "<p>Which?</p><script>alert(1)</script>" }),
            &["/text"],
        ),
        (
            json!({ "text": "<details><summary>Hint</summary><p>It is red.</p></details><p>Which?</p>" }),
            &["/text"],
        ),
        (
            json!({ "text": "Which? <p>Mars</p>", "right": null }),
            &["/text", "/right"],
        ),
        (json!({ "text": "<p>?</p>" }), &["/title"]),
        (json!({ "language": "" }), &["/language"]),
        (json!({ "language": null }), &["/language"]),
        (json!({ "kind": "two_answers" }), &["/kind"]),
        (json!({ "points": 1000.5 }), &["/points"]),
        (json!({ "points": 0.125 }), &["/points"]),
        (json!({ "questions": 0 }), &["/questions"]),
        (
            json!({ "text": "<p>Which?<img src=\"a.png\" alt=\"\" onerror=\"alert(1)\"/></p>" }),
            &["/text"],
        ),
        (
            json!({ "text": "<p><img src=\"mars.png\" alt=\"Mars\"/></p>" }),
            &["/title"],
        ),
        (
            json!({ "text": "<p>Which?<img src=\"mars.png\"/></p>", "right": null }),
            &["/text", "/right"],
        ),
        (
            json!({ "options": options(1), "right": "O0" }),
            &["/options"],
        ),
        (
            json!({ "options": [{ "id": "B", "text": "Mars" }, { "id": "B", "text": "" }] }),
            &["/options/1/id", "/options/1/text"],
        ),
        (
            json!({ "options": [{ "id": "1", "text": "<p>Mars</p>" }, { "id": "B" }] }),
            &["/options/0/id", "/options/0/text", "/options/1/text"],
        ),
    ];
    let cases = cases.map(|(changes, expected)| (request(&changes), expected));
    assert_refused(&cases).await;
}

/// platform/questions#Picture without a description
#[tokio::test]
async fn a_picture_without_a_description_is_named_by_its_number() {
    let text = r#"<p>Which?<img src="a.png" alt="Mars"/><img src="b.png"/></p>"#;
    let refused = stated_question(&request(&json!({ "text": text }))).await;
    let refused = refused.expect_err("a refusal");
    assert_eq!(refused[0].field, "/text");
    let detail = &refused[0].detail;
    assert!(detail.contains("what picture 2 shows"), "{detail}");
}

/// The request of the kind `kind` that states `members` in the place of the
/// options and the right one.
pub(crate) fn of_kind(kind: &str, members: &Value) -> Value {
    let mut changes = json!({ "kind": kind, "options": null, "right": null });
    let stated = changes.as_object_mut().expect("an object");
    stated.extend(members.as_object().expect("an object").clone());
    request(&changes)
}

/// platform/questions#Any number may be chosen
#[tokio::test]
async fn answers_to_choose_out_of_their_bounds_are_refused_naming_each_member() {
    let columns = json!([{ "id": "T", "text": "True" }, { "id": "F", "text": "False" }]);
    let scored = |points: [Option<u32>; 2]| {
        let mut options = options(2);
        for (option, points) in options.iter_mut().zip(points) {
            if let Some(points) = points {
                option["points"] = json!(points);
            }
        }
        json!(options)
    };
    let each_right = |choose: &Value| {
        of_kind(
            "several_answers",
            &json!({
                "options": options(5),
                "right": ["O1", "O2"],
                "points_for": "each_right",
                "choose": choose,
            }),
        )
    };
    let cases: [(Value, &[&str]); 12] = [
        (
            request(&json!({ "options": scored([Some(1), None]), "right": "O0" })),
            &["/options"],
        ),
        (
            request(&json!({
                "options": scored([Some(1), Some(0)]),
                "right": "O0",
                "points": 1,
                "wrong_costs": 1,
            })),
            &["/wrong_costs", "/points"],
        ),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": [] }),
            ),
            &["/right"],
        ),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": ["O1", "O1"] }),
            ),
            &["/right/1"],
        ),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": ["O3"], "points_for": "most" }),
            ),
            &["/right/0", "/points_for"],
        ),
        (each_right(&json!(null)), &["/choose/greatest"]),
        (each_right(&json!({ "least": 1 })), &["/choose/greatest"]),
        (each_right(&json!({ "greatest": 3 })), &["/choose/greatest"]),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": ["O1"], "wrong_costs": 1 }),
            ),
            &["/wrong_costs"],
        ),
        (
            of_kind(
                "statements",
                &json!({
                    "columns": columns,
                    "statements": [
                        { "id": "S1", "text": "Mars is red.", "right": ["T"] },
                        { "id": "T", "text": "Mars is a star.", "right": ["F"] },
                        { "id": "S3", "text": "Mars is flat.", "right": ["S1"] },
                    ],
                }),
            ),
            &["/statements/1/id", "/statements/2/right/0"],
        ),
        (
            of_kind(
                "statements",
                &json!({
                    "columns": columns,
                    "statements": [{ "id": "S1", "text": "Mars is red.", "right": ["T"] }],
                    "points_for": "each_right",
                }),
            ),
            &["/points_for"],
        ),
        (
            of_kind(
                "statements",
                &json!({ "columns": columns, "statements": [] }),
            ),
            &["/statements"],
        ),
    ];
    assert_refused(&cases).await;
}

/// platform/questions#Right option that gives fewer points
#[tokio::test]
async fn a_right_option_that_gives_fewer_points_than_another_is_refused() {
    let mut scored = options(2);
    for (option, points) in scored.iter_mut().zip([1, 5]) {
        option["points"] = json!(points);
    }
    let of_right = |right: &str| request(&json!({ "options": scored, "right": right }));

    assert_refused(&[(of_right("O0"), &["/right"])]).await;
    let best = stated_question(&of_right("O1")).await;
    best.expect("a question whose right option gives the most");
}

/// platform/questions#Whole number of more than 15 digits
#[tokio::test]
async fn a_whole_number_of_too_many_digits_is_refused_as_a_number_and_not_as_a_text() {
    let accepting = |answer: &str, number: &str| {
        of_kind(
            "typed",
            &json!({ "answer": answer, "accepted": ["0.5", number] }),
        )
    };
    for number in ["3201011508990001", "-3201011508990001.0"] {
        let refused = stated_question(&accepting("number", number)).await;
        let refused = refused.expect_err("a refusal");
        let [error] = refused.as_slice() else {
            panic!("one member is at fault: {refused:?}");
        };
        assert_eq!(error.field, "/accepted/1");
        assert_eq!(
            error.detail,
            "must have at most 15 digits where it is whole; accept a longer one as a text"
        );
        stated_question(&accepting("text", number))
            .await
            .expect("a question");
    }
}

#[tokio::test]
async fn answers_typed_written_or_spoken_out_of_their_bounds_are_refused_naming_each_member() {
    let cases: [(Value, &[&str]); 9] = [
        (
            of_kind("typed", &json!({ "accepted": ["4"] })),
            &["/answer"],
        ),
        (
            of_kind(
                "typed",
                &json!({ "answer": "number", "accepted": ["4", "4.0"] }),
            ),
            &["/accepted/1"],
        ),
        (
            of_kind("typed", &json!({ "answer": "number", "accepted": ["3,5"] })),
            &["/accepted/0"],
        ),
        (
            of_kind(
                "typed",
                &json!({ "answer": "text", "accepted": ["Mars", " MARS ", "", " "] }),
            ),
            &["/accepted/1", "/accepted/2", "/accepted/3"],
        ),
        (
            of_kind(
                "typed",
                &json!({
                    "answer": "text",
                    "accepted": ["Straße", "STRASSE", "Hué", "hue\u{301}", "Al Hué", "al\u{a0} hué"],
                }),
            ),
            &["/accepted/1", "/accepted/3", "/accepted/5"],
        ),
        (
            of_kind(
                "essay",
                &json!({ "least_words": 250, "greatest_words": 100 }),
            ),
            &["/least_words"],
        ),
        (
            of_kind("essay", &json!({ "greatest_words": 0 })),
            &["/greatest_words"],
        ),
        (
            of_kind(
                "spoken",
                &json!({ "prepare_seconds": 0, "speak_seconds": 0 }),
            ),
            &["/speak_seconds"],
        ),
        (
            of_kind(
                "essay",
                &json!({ "guide": "<audio src=\"a.mp3\"/>", "explanation": "<audio src=\"a.mp3\"/>" }),
            ),
            &["/guide", "/explanation"],
        ),
    ];
    assert_refused(&cases).await;
}

/// platform/questions#Recording in two parts
#[tokio::test]
async fn a_sound_or_a_video_that_nothing_stands_for_is_refused_naming_it() {
    let part = |id: &str| {
        json!({
            "id": id, "kind": "typed", "text": "<p>What?</p><audio src=\"a.mp3\"/>",
            "answer": "text", "accepted": ["Mars"],
        })
    };
    let cases: [(Value, &[&str]); 8] = [
        (
            request(&json!({ "text": "<p>Listen.</p><audio src=\"a.mp3\"/>" })),
            &["/sounds"],
        ),
        (
            request(&json!({
                "text": "<p>Listen.</p><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3" }],
            })),
            &["/sounds/0/transcript"],
        ),
        (
            request(&json!({
                "text": "<p>Listen.</p><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3", "transcript": "<p>Mars.</p>", "tests_listening": true, "plays": 11 }],
            })),
            &["/sounds/0/tests_listening", "/sounds/0/plays"],
        ),
        (
            request(&json!({
                "text": "<p>Listen.</p><audio src=\"a.mp3\"/>",
                "sounds": [
                    { "file": "a.mp3", "transcript": "" },
                    { "file": "a.mp3", "tests_listening": true },
                    { "file": "b.mp3", "tests_listening": true },
                ],
            })),
            &["/sounds/0/transcript", "/sounds/1/file", "/sounds/2/file"],
        ),
        (
            request(
                &json!({ "text": "<p>Listen.</p><audio src=\"a.mp3\"/><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3", "tests_listening": true }] }),
            ),
            &["/text"],
        ),
        (
            of_kind(
                "parts",
                &json!({
                    "parts": [part("p1"), part("p2")],
                    "sounds": [{ "file": "a.mp3", "tests_listening": true }],
                }),
            ),
            &["/parts/1/text"],
        ),
        (
            request(&json!({
                "text": "<p>Look.</p><video src=\"a.mp4\"/>",
                "explanation": "<video src=\"a.mp4\"/>",
                "videos": [{ "file": "a.mp4", "says_nothing": true }],
            })),
            &["/explanation"],
        ),
        (
            request(&json!({ "explanation": "<video/>" })),
            &["/explanation"],
        ),
    ];
    assert_refused(&cases).await;
}

#[tokio::test]
async fn what_could_not_be_read_again_is_refused() {
    let refused: &[&str] = &["/text"];
    let cases = [
        json!({ "title": "Mars\u{fffe}" }),
        json!({ "text": "<p id=\"a\">Which?</p>", "explanation": "<p id=\"a\">Mars.</p>" }),
    ]
    .map(|changes| (request(&changes), refused));
    assert_refused(&cases).await;
}

#[tokio::test]
async fn a_passage_out_of_its_bounds_is_refused_naming_each_member() {
    let passage = json!({ "title": "Mars", "language": "en", "text": "<p>Mars is red.</p>" });
    let with = |changes: Value| {
        let mut passage = passage.clone();
        for (name, value) in changes.as_object().expect("an object") {
            passage[name] = value.clone();
        }
        passage
    };
    let cases: [(Value, &[&str]); 5] = [
        (json!({}), &["/title", "/language", "/text"]),
        (with(json!({ "title": "Mars\u{fffe}" })), &["/text"]),
        (with(json!({ "title": "a".repeat(201) })), &["/title"]),
        (
            with(json!({ "text": "<p>Mars</p><script>alert(1)</script>" })),
            &["/text"],
        ),
        (
            with(json!({
                "text": "<p>Mars</p><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3", "tests_listening": true, "plays": 2 }],
            })),
            &["/sounds/0/plays"],
        ),
    ];
    for (body, expected) in cases {
        let refused = stated_passage(&body).await.expect_err("a refusal");
        let fields: Vec<&str> = refused.iter().map(|error| &*error.field).collect();
        assert_eq!(fields, expected, "{body}: {refused:?}");
    }
}
