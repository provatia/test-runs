//! The answers of the kinds beyond choosing and typing that are refused: how
//! many are chosen, pairs, orders, places in texts and on pictures, parts,
//! and looks.

use serde_json::{Value, json};

use crate::refused::{assert_refused, of_kind, options, request};
use crate::support::stated_question;

/// The member that the request of a question of the kind `kind` is refused
/// for, when `changes` replace members of `members`.
fn cases<const N: usize>(
    kind: &str,
    members: &Value,
    changes: [(Value, &'static [&'static str]); N],
) -> [(Value, &'static [&'static str]); N] {
    changes.map(|(changes, expected)| {
        let mut members = members.clone();
        let stated = members.as_object_mut().expect("an object");
        stated.extend(changes.as_object().expect("an object").clone());
        (of_kind(kind, &members), expected)
    })
}

/// platform/questions#More to choose than are right
#[tokio::test]
async fn a_number_to_choose_that_no_right_answer_meets_is_refused() {
    let several = json!({ "options": options(4), "right": ["O0", "O1"] });
    let cases = cases(
        "several_answers",
        &several,
        [
            (json!({ "choose": { "least": 3 } }), &["/choose/least"]),
            (
                json!({ "choose": { "least": 0, "greatest": 5 } }),
                &["/choose/least", "/choose/greatest"],
            ),
            (
                json!({ "choose": { "greatest": 1 } }),
                &["/choose/greatest"],
            ),
            (
                json!({ "choose": { "text": "Two at most." } }),
                &["/choose/text"],
            ),
        ],
    );
    assert_refused(&cases).await;
}

/// A question of each kind that holds a list of lines, with `texts` for them,
/// the member that holds the list, and what the refusal of one says.
fn listing(texts: &[&str]) -> [(Value, &'static str, &'static str); 6] {
    let lines = texts.iter().enumerate();
    let list: Value = lines
        .clone()
        .map(|(at, text)| json!({ "id": format!("O{at}"), "text": text }))
        .collect();
    let statements: Value = lines
        .map(|(at, text)| json!({ "id": format!("S{at}"), "text": text, "right": ["O0"] }))
        .collect();
    let statement = json!([{ "id": "S0", "text": "They", "right": ["O0"] }]);
    let gap = json!([{ "id": "g1", "right": "O0" }]);
    let gap_with_list = json!([{ "id": "g1", "right": "O0", "choices": list }]);
    let text = "<p>They <span id=\"g1\"/> here.</p>";
    [
        (
            "one_answer",
            json!({ "options": list, "right": "O0" }),
            "/options",
            "an option",
        ),
        (
            "several_answers",
            json!({ "options": list, "right": ["O0"] }),
            "/options",
            "an option",
        ),
        (
            "statements",
            json!({ "columns": options(2), "statements": statements }),
            "/statements",
            "a statement",
        ),
        (
            "statements",
            json!({ "as_pairs": true, "columns": list, "statements": statement }),
            "/columns",
            "takes",
        ),
        (
            "gaps",
            json!({ "filled": "from_list", "text": text, "gaps": gap_with_list }),
            "/gaps/0/choices",
            "a choice",
        ),
        (
            "gaps",
            json!({ "filled": "from_bank", "text": text, "gaps": gap, "bank": list }),
            "/bank",
            "uses",
        ),
    ]
    .map(|(kind, members, list, says)| (of_kind(kind, &members), list, says))
}

/// platform/questions#Word needed in two gaps
#[tokio::test]
async fn a_line_that_reads_the_same_as_one_before_it_is_refused() {
    let picture = "<img src=\"a.png\"  alt=\"A map\"/>";
    for texts in [
        [
            "is",
            "caf\u{e9}  noir",
            " cafe\u{301}\u{a0}n\u{ad}oir\u{200b} ",
        ],
        ["is", "夏目\u{3000}漱石", "夏目 漱石"],
        ["is", picture, picture],
    ] {
        for (body, list, says) in listing(&texts) {
            let refused = stated_question(&body).await.expect_err("a refusal");
            let fields: Vec<_> = refused.iter().map(|error| &error.field).collect();
            assert_eq!(fields, [&format!("{list}/2/text")]);
            assert!(refused[0].detail.contains(says), "{refused:?}");
        }
    }
}

/// platform/questions#Option that only decorates
#[tokio::test]
async fn a_line_that_says_nothing_is_refused() {
    let silent = [
        ["<img src=\"a.png\" alt=\"\"/>", "\u{200b}"],
        ["<em><img src=\"a.png\" alt=\" \"/></em>", "<b> </b>"],
        [
            "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mrow/></math>",
            "<i/>",
        ],
    ];
    for [one, other] in silent {
        for (body, list, _) in listing(&["is", one, other]) {
            let refused = stated_question(&body).await.expect_err("a refusal");
            let fields: Vec<_> = refused.iter().map(|error| &error.field).collect();
            let expected = [1, 2].map(|index| format!("{list}/{index}/text"));
            assert_eq!(fields, expected.each_ref(), "{body}");
        }
        let words = json!({
            "text": format!("<p>Mars <span id=\"w1\">is</span> <span id=\"w2\">{one}</span></p>"),
            "right": ["w1"],
        });
        assert_refused(&[(of_kind("words", &words), &["/text"])]).await;
    }
}

/// platform/questions#Same word with another picture
#[tokio::test]
async fn lines_of_which_a_candidate_sees_or_hears_that_they_differ_are_taken() {
    let texts = [
        "x",
        "<b>x</b>",
        "<span xml:lang=\"es\">x</span>",
        "<img src=\"a.png\" alt=\"x\"/>",
        "<img src=\"b.png\" alt=\"x\"/>",
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi></math>",
    ];
    for (body, ..) in listing(&texts) {
        stated_question(&body).await.expect("a question");
    }
}

#[tokio::test]
async fn pairs_beyond_what_a_column_takes_or_a_table_holds_are_refused() {
    let pairs = json!({
        "as_pairs": true,
        "columns": [
            { "id": "J", "text": "Jakarta", "takes": 1 },
            { "id": "K", "text": "Kyoto" },
        ],
        "statements": [
            { "id": "S1", "text": "Indonesia", "right": ["J"] },
            { "id": "S2", "text": "Japan", "right": ["K"] },
        ],
    });
    let both = json!([
        { "id": "S1", "text": "Indonesia", "right": ["J"] },
        { "id": "S2", "text": "Japan", "right": ["K", "J"] },
    ]);
    let cases = cases(
        "statements",
        &pairs,
        [
            (json!({ "statements": both }), &["/statements/1/right/1"]),
            (
                json!({ "as_pairs": false, "statements": both }),
                &["/statements/1/right"],
            ),
            (
                json!({ "choose": { "greatest": 3 } }),
                &["/choose/greatest"],
            ),
        ],
    );
    assert_refused(&cases).await;
}

/// platform/questions#Gap that no answer names
/// platform/questions#Sound after a gap
#[tokio::test]
async fn gaps_that_the_text_and_the_answers_do_not_both_hold_are_refused() {
    let gaps = json!({
        "text": "<p>Mars <span id=\"g1\"/> red and <span id=\"g2\"/> two moons.</p>",
        "filled": "from_bank",
        "bank": [{ "id": "A", "text": "is", "uses": 1 }, { "id": "B", "text": "has" }],
        "gaps": [{ "id": "g1", "right": "A" }, { "id": "g2", "right": "B" }],
    });
    let cases = cases(
        "gaps",
        &gaps,
        [
            (
                json!({ "gaps": [{ "id": "g1", "right": "A" }] }),
                &["/gaps"],
            ),
            (
                json!({ "gaps": [{ "id": "g1", "right": "A" }, { "id": "g2", "right": "A" }] }),
                &["/gaps/1/right"],
            ),
            (
                json!({ "gaps": [
                    { "id": "g1", "right": "C" },
                    { "id": "g1", "right": "B" },
                    { "id": "g3", "right": "B" },
                ] }),
                &["/gaps/0/right", "/gaps/1/id", "/gaps/2/id"],
            ),
            (
                json!({ "bank": [{ "id": "g1", "text": "is" }, { "id": "B", "text": "has" }] }),
                &["/bank/0/id"],
            ),
            (json!({ "text": "<p>Mars is red.</p>" }), &["/text"]),
            (
                json!({ "text": "<p>Mars <span id=\"g1\">is</span> <span id=\"g2\"/>.</p>" }),
                &["/text"],
            ),
            (
                json!({ "text": "<p>Mars <span id=\"g1\"/></p><blockquote><span id=\"g2\"/></blockquote>" }),
                &["/text"],
            ),
            (
                json!({ "text": "<p>Mars <span id=\"g1\"/> <span id=\"SCORE\"/></p>" }),
                &["/text"],
            ),
            (
                json!({
                    "text": "<p>Mars <span id=\"g1\"/> red.</p><audio src=\"a.mp3\"/><p>It <span id=\"g2\"/> two moons.</p>",
                    "sounds": [{ "file": "a.mp3", "tests_listening": true }],
                }),
                &["/text"],
            ),
            (json!({ "filled": "spoken" }), &["/filled"]),
        ],
    );
    assert_refused(&cases).await;
    let typed = json!({
        "text": "<p>Mars <span id=\"g1\"/> red.</p>",
        "filled": "typed",
        "gaps": [{ "id": "g1", "answer": "number", "accepted": ["four"], "width": 0 }],
    });
    let refused: &[&str] = &["/gaps/0/accepted/0", "/gaps/0/width"];
    assert_refused(&[(of_kind("gaps", &typed), refused)]).await;
}

/// platform/questions#Dashes without their number
#[tokio::test]
async fn gaps_with_dashes_state_a_width_of_1_to_20() {
    let dashed = |gap: &str| {
        json!({
            "text": "<p>The ro<span id=\"g1\"/> and the pla<span id=\"g2\"/>.</p>",
            "filled": "typed",
            "dashes": true,
            "gaps": [
                { "id": "g1", "answer": "text", "accepted": ["ver"], "width": 20 },
                serde_json::from_str::<Value>(gap).expect("JSON"),
            ],
        })
    };
    let refused: &[&str] = &["/gaps/1/width"];
    let cases = [
        r#"{ "id": "g2", "answer": "text", "accepted": ["net"] }"#,
        r#"{ "id": "g2", "answer": "text", "accepted": ["net"], "width": 21 }"#,
        r#"{ "id": "g2", "answer": "text", "accepted": ["net"], "width": 0 }"#,
    ]
    .map(|gap| (of_kind("gaps", &dashed(gap)), refused));
    assert_refused(&cases).await;
}

#[tokio::test]
async fn words_to_mark_that_the_text_does_not_hold_are_refused() {
    let words = json!({
        "text": "<p>Mars <span id=\"w1\">are</span> <span id=\"w2\">red</span>.</p>",
        "right": ["w1"],
    });
    let cases = cases(
        "words",
        &words,
        [
            (
                json!({ "right": ["w3", "w1", "w1"] }),
                &["/right/0", "/right/2"],
            ),
            (
                json!({ "text": "<p>Mars <span id=\"w1\">is <span id=\"w2\">red</span></span>.</p>" }),
                &["/text"],
            ),
            (
                json!({ "text": "<p>Mars <span id=\"w1\" class=\"a\">is</span> red.</p>" }),
                &["/text"],
            ),
            (
                json!({
                    "text": "<p>Mars <span id=\"w1\">are</span> red.</p><video src=\"a.mp4\"/>",
                    "videos": [{ "file": "a.mp4", "says_nothing": true }],
                }),
                &["/text"],
            ),
        ],
    );
    assert_refused(&cases).await;
}

/// platform/questions#Place without a name
/// platform/questions#Place outside the picture
/// platform/questions#Outline without an area
#[tokio::test]
async fn a_place_without_a_name_or_an_area_or_outside_the_picture_is_refused() {
    let place = |changes: Value| {
        let mut place = json!({
            "id": "J", "name": "Java", "shape": "rectangle", "left": 5, "top": 5, "width": 5, "height": 5,
        });
        for (name, value) in changes.as_object().expect("an object") {
            place[name] = value.clone();
        }
        place
    };
    let circle = |x: u32| json!({ "id": "B", "name": "Bali", "shape": "circle", "x": x, "y": 20, "radius": 10 });
    let nameless = json!({ "id": "B", "shape": "circle", "x": 50, "y": 20, "radius": 10 });
    let outline = |corners: Value| json!({ "id": "O", "name": "Ambon", "shape": "outline", "corners": corners });
    let places = json!({
        "picture": { "file": "map.png", "description": "A map", "width": 100, "height": 40 },
        "places": [place(json!({}))],
        "right": ["J"],
    });
    let cases = cases(
        "places",
        &places,
        [
            (
                json!({ "places": [place(json!({})), nameless] }),
                &["/places/1/name"],
            ),
            (
                json!({ "places": [place(json!({ "width": 96 }))] }),
                &["/places/0/width"],
            ),
            (
                json!({ "places": [place(json!({ "width": 0, "top": 41 }))] }),
                &["/places/0/top", "/places/0/width"],
            ),
            (
                json!({ "places": [place(json!({})), circle(95), circle(50)] }),
                &["/places/1/radius", "/places/2/id"],
            ),
            (
                json!({ "places": [place(json!({})), outline(json!([[0, 0], [1, 1]]))] }),
                &["/places/1/corners"],
            ),
            (
                json!({ "places": [place(json!({})), outline(json!([[0, 0], [1], [1, 41]]))] }),
                &["/places/1/corners/1", "/places/1/corners/2"],
            ),
            (
                json!({ "places": [
                    outline(json!([[7, 7], [7, 7], [7, 7]])),
                    json!({ "id": "B", "name": "Buru", "shape": "outline", "corners": [[0, 1], [10, 6], [20, 11]] }),
                ] }),
                &["/places/0/corners", "/places/1/corners"],
            ),
            (json!({ "picture": null }), &["/picture"]),
            (
                json!({ "picture": { "file": "", "description": " ", "width": 0, "height": 40 } }),
                &["/picture/file", "/picture/description", "/picture/width"],
            ),
            (
                json!({ "picture": { "file": "map\u{B}.png", "description": "A\u{1B} map", "width": 100, "height": 40 } }),
                &["/picture/file", "/picture/description"],
            ),
        ],
    );
    assert_refused(&cases).await;
}

/// platform/questions#Essay as a part
#[tokio::test]
async fn a_part_that_no_question_holds_is_refused() {
    let words = |id: &str, mark: &str| {
        json!({
            "id": id,
            "kind": "words",
            "text": format!("<p>Mars <span id=\"{mark}\">are</span> red.</p>"),
            "right": [mark],
        })
    };
    let number = json!({
        "id": "p2", "kind": "typed", "text": "<p>How many?</p>", "answer": "number", "accepted": ["2"],
        "wrong_costs": 1,
    });
    let mut apart = words("p1", "w1");
    apart["points"] = json!(1);
    let essay = json!({ "id": "p2", "kind": "essay", "text": "<p>Why?</p>", "least_words": 10 });
    let parts = json!({ "parts": [words("p1", "w1"), number] });
    let cases = cases(
        "parts",
        &parts,
        [
            (
                json!({ "parts": [words("p1", "w1"), essay] }),
                &["/parts/1/kind"],
            ),
            (json!({ "parts": [words("p1", "w1")] }), &["/parts"]),
            (
                json!({ "parts": [words("p1", "w1"), words("p1", "w2")] }),
                &["/parts/1/id"],
            ),
            (
                json!({ "parts": [words("p1", "w1"), words("p2", "p1")] }),
                &["/parts/1/text"],
            ),
            (
                json!({ "points": 2, "parts": [apart, number] }),
                &["/parts/0/points", "/parts/1/wrong_costs"],
            ),
            (json!({ "look": { "columns": 2 } }), &["/look"]),
        ],
    );
    assert_refused(&cases).await;
}

#[tokio::test]
async fn a_look_that_the_answers_do_not_have_and_instructions_with_a_sound_are_refused() {
    let cases: [(Value, &[&str]); 5] = [
        (
            request(&json!({ "look": { "width": 5, "lines": 5 } })),
            &["/look/width", "/look/lines"],
        ),
        (
            request(&json!({ "look": { "columns": 6, "labels": "roman" } })),
            &["/look/labels", "/look/columns"],
        ),
        (
            request(&json!({ "look": { "kept": ["onclick=alert(1)", "qti-match-tabular"] } })),
            &["/look/kept/0", "/look/kept/1"],
        ),
        (
            request(&json!({ "look": { "kept": ["data-a=1", "data-a=2", "data-b=\u{B}"] } })),
            &["/look/kept/1", "/look/kept/2"],
        ),
        (
            request(&json!({ "instructions": "<audio src=\"a.mp3\"/>" })),
            &["/instructions"],
        ),
    ];
    assert_refused(&cases).await;
}

/// platform/questions#Video without captions
#[tokio::test]
async fn a_video_and_help_that_do_not_match_the_texts_are_refused() {
    let captions = json!({ "file": "mars.vtt", "language": "id" });
    let explained = json!({ "id": "orbit", "explanation": "<p>A path</p>" });
    let shown = json!({
        "options": options(2),
        "right": "O0",
        "text": r#"<video src="mars.mp4"/><p>An <span data-catalog-idref="orbit">orbit</span>?</p>"#,
        "videos": [{ "file": "mars.mp4", "captions": captions }],
        "help": [explained],
    });
    let spoken = |video: Value| json!({ "videos": [video] });
    let cases = cases(
        "one_answer",
        &shown,
        [
            (json!({ "videos": [] }), &["/videos"]),
            (
                spoken(json!({ "file": "mars.mp4" })),
                &["/videos/0/captions"],
            ),
            (
                spoken(json!({ "file": "mars.mp4", "captions": "mars.vtt" })),
                &["/videos/0/captions"],
            ),
            (
                spoken(json!({ "file": "mars.mp4", "captions": captions, "says_nothing": true })),
                &["/videos/0/says_nothing"],
            ),
            (
                json!({ "text": r#"<video src="mars.mp4"><track src="mars.vtt"/></video>"#, "help": [], "title": "Mars" }),
                &["/text"],
            ),
            (
                json!({ "text": r#"<img src="mars.png" alt=""/>"#, "help": [], "videos": [], "title": 4 }),
                &["/title"],
            ),
            (
                json!({ "explanation": r#"<video src="venus.mp4"/>"# }),
                &["/videos"],
            ),
            (
                json!({ "text": r#"<p>An <span data-catalog-idref="orbit">orbit</span>?</p>"#, "explanation": r#"<video src="mars.mp4" onplay="go()"/>"# }),
                &["/explanation"],
            ),
            (json!({ "help": [] }), &["/help"]),
            (
                json!({ "explanation": "<p data-catalog-idref=\"orbit\">A path</p>" }),
                &["/explanation"],
            ),
            (
                json!({ "help": [explained, { "id": "star", "explanation": "<p>A sun</p>" }] }),
                &["/help"],
            ),
            (
                json!({ "help": [{ "id": "orbit" }] }),
                &["/help/0/explanation"],
            ),
            (
                json!({ "help": [{ "id": "video-1", "explanation": "<p>A path</p>" }] }),
                &["/help/0/id"],
            ),
            (
                json!({ "help": [{ "id": "orbit", "translations": [
                    { "language": "id", "text": "<p>Garis edar</p>" },
                    { "language": "ID", "text": "<p>Orbit</p>" },
                ] }] }),
                &["/help/0/translations/1/language"],
            ),
        ],
    );
    assert_refused(&cases).await;
}
