//! Questions and passages stated in JSON, as the API writes them, and read
//! from it.

use std::fmt::Debug;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use provatia_api::{InvalidField, text};
use provatia_authoring::questions::gaps::{Filled, TypedGap};
use provatia_authoring::questions::typed::Accepted;
use provatia_authoring::questions::{Answers, Question};
use provatia_qti::as_seen;
use serde::Serialize;
use serde_json::{Value, json};

use crate::any::{any_passage, any_question};
use crate::refused::of_kind;
use crate::scoring::{assert_scores, text};
use crate::support::{identifier, stated_passage, stated_question};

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

/// A gap may have the name of the response to a typed answer, as the only gap
/// of an imported item does.
#[tokio::test]
async fn one_gap_is_read_as_a_gap_whatever_its_name_and_its_place() {
    let typed = json!({ "answer": "text", "accepted": ["Mars"] });
    let choices = json!([{ "id": "A", "text": "Mars" }, { "id": "B", "text": "Venus" }]);
    let listed = json!({ "choices": choices, "right": "A" });
    for (filled, gap) in [("typed", typed), ("from_list", listed)] {
        for (id, points_for, end) in [
            ("g1", "all", ""),
            ("RESPONSE", "all", ""),
            ("RESPONSE", "each", ""),
            ("RESPONSE", "each", " now"),
        ] {
            let mut gap = gap.clone();
            gap["id"] = json!(id);
            let stated = json!({
                "text": format!("<p>It is <span id=\"{id}\"/>{end}</p>"),
                "filled": filled, "gaps": [gap], "points_for": points_for, "points": 2,
            });
            let question = stated_question(&of_kind("gaps", &stated)).await;
            let question = question.expect("a question");
            let read = Question::read(&question.document(&identifier("q1")));
            assert_eq!(read, Ok(question), "{stated}");
        }
    }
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

/// The question whose one answer is typed and any of `texts`.
async fn accepting(texts: &[&str]) -> Question {
    let answer = json!({ "answer": "text", "accepted": texts });
    let question = stated_question(&of_kind("typed", &answer)).await;
    question.expect("a question")
}

/// platform/questions#Accepted text with a no-break space
/// platform/questions#Accepted text with a soft hyphen
#[tokio::test]
async fn an_accepted_text_is_kept_as_a_reader_sees_it() {
    let texts = [
        ("Olympus\u{a0}Mons", "Olympus Mons"),
        ("Mons  \u{2009}Olympus\tMons", "Mons Olympus Mons"),
        ("夏目\u{3000}漱石", "夏目\u{3000}漱石"),
        ("foto\u{ad}sin\u{200b}tesis\u{200e}", "fotosintesis"),
        ("می\u{200c}خواهم", "می\u{200c}خواهم"),
    ];
    let question = accepting(&texts.map(|(copied, _)| copied)).await;
    let kept = texts.map(|(_, kept)| kept.to_owned());
    assert_eq!(accepted(&question.answers), &Accepted::Text(kept.to_vec()));
    for (copied, kept) in texts {
        assert_scores(&question, &[(text(kept), 1.0), (text(copied), 1.0)]);
    }
}

/// platform/questions#Apostrophe of a word processor
/// platform/questions#Range of years
/// platform/questions#Title in quotation marks
/// platform/questions#Hyphen that a telephone types as a dash
/// platform/questions#Backtick for an apostrophe
/// platform/questions#Full stop behind an answer
#[tokio::test]
async fn a_text_is_accepted_with_any_dash_and_apostrophe_and_as_a_word_processor_writes_it() {
    let cases: [(&str, &[&str], &str); 28] = [
        ("Al-Qur’an", &["Al-Qur'an", "AL-QUR’AN"], "Al-Quran"),
        ("Isra' Mi'raj", &["Isra’ Mi’raj"], "Isra Miraj"),
        ("‘Isya’", &["'Isya'", "’Isya’"], "Isya"),
        ("Jakarta", &["jakarta.", "Jakarta. "], "Jakarta,"),
        ("anak-anak", &["anak–anak."], "anak-anak.."),
        ("Mars.", &["mars."], "Mars"),
        ("Mars?", &["mars?"], "Mars?."),
        ("Dr.", &["DR."], "Dr"),
        (
            "Kuala Lumpur",
            &["Kuala  Lumpur", "kuala lumpur "],
            "KualaLumpur",
        ),
        ("café", &["CAFÉ", "cafe\u{301}"], "cafe"),
        ("İstanbul", &["İSTANBUL"], "istanbul"),
        ("'Isya'", &["‘Isya’", "’Isya’"], "Isya"),
        ("Ka‘bah", &["Ka'bah", "Ka’bah"], "Kabah"),
        ("Jumʼat", &["Jum'at", "Jum’at"], "Jumat"),
        ("“Aku”", &["\"Aku\"", "“aku”"], "Aku"),
        ("(\"'Aku'\")", &["(“‘Aku’”)"], "(“Aku”)"),
        ("dan…", &["dan..."], "dan"),
        ("dan...", &["dan…"], "dan.."),
        (
            "1945–1949",
            &["1945-1949", "1945—1949", "1945−1949"],
            "19451949",
        ),
        (
            "anak-anak",
            &[
                "anak–anak",
                "Anak—anak",
                "anak‑anak",
                "anak‐anak",
                "anak−anak",
            ],
            "anak - anak",
        ),
        (
            "Jum'at",
            &["Jum`at", "Jumʼat", "Jum´at", "Jum‘at", "Jumʿat", "Jum＇at"],
            "Jum\"at",
        ),
        ("Jum`at", &["Jum'at", "Jum’at", "Jum´at"], "Jumat"),
        (
            "Qur’an – 1945",
            &[
                "Qur'an - 1945",
                "Qur’an - 1945",
                "Qur’an — 1945",
                "Qur`an - 1945",
            ],
            "-",
        ),
        (
            "Al-Qur'an - 1945",
            &["Al-Qur'an – 1945", "Al-Qur’an — 1945", "Al–Qur’an – 1945"],
            "Al-Qur'an 1945",
        ),
        ("5-3", &["5–3"], "5 - 3"),
        ("10", &[" 10 "], "10-5"),
        ("`ls`", &["`LS`"], "'ls'"),
        ("'ls' -a", &["‘ls’ –a"], "`ls` -a"),
    ];
    for (stated, typed, other) in cases {
        let question = accepting(&[stated]).await;
        let kept = Accepted::Text(vec![stated.to_owned()]);
        assert_eq!(accepted(&question.answers), &kept);
        for typed in [stated].iter().chain(typed) {
            assert_scores(&question, &[(text(typed), 1.0)]);
        }
        assert_scores(&question, &[(text(other), 0.0)]);
        let document = question.document(&identifier("q1"));
        assert_eq!(Question::read(&document), Ok(question));
    }
    let twenty: Vec<_> = (1..=20).map(|number| format!("{number}’s")).collect();
    let texts: Vec<_> = twenty.iter().map(String::as_str).collect();
    let question = accepting(&texts).await;
    assert_eq!(accepted(&question.answers), &Accepted::Text(twenty));
    assert_scores(&question, &[(text("20's"), 1.0)]);
}

/// platform/questions#Right answer stated twice
#[tokio::test]
async fn an_answer_that_one_before_it_accepts_is_not_kept() {
    let texts = [
        "Mars",
        "Ma\u{ad}rs",
        " MARS ",
        "Al-Qur’an",
        "Al-Qur'an",
        "Straße",
        "STRASSE",
        "Hué",
        "hue\u{301}",
        "1945-1949",
        "1945–1949",
        "1945—1949",
        "Mars.",
        "Dr.",
        "Dr",
    ];
    let question = accepting(&texts).await;
    let kept = [
        "Mars",
        "Al-Qur’an",
        "Straße",
        "Hué",
        "1945-1949",
        "Dr.",
        "Dr",
    ];
    let kept = Accepted::Text(kept.map(str::to_owned).to_vec());
    assert_eq!(accepted(&question.answers), &kept);

    let numbers = json!({ "answer": "number", "accepted": ["4", "2.50", "4.0", "2.5"] });
    let question = stated_question(&of_kind("typed", &numbers)).await;
    let kept = ["4", "2.5"].map(|number| number.parse().expect("a number"));
    let question = question.expect("a question");
    assert_eq!(
        accepted(&question.answers),
        &Accepted::Number(kept.to_vec())
    );
}

/// A name and an answer are read by two libraries, of which neither knows the
/// other.
#[test]
fn what_shows_nothing_in_a_name_shows_nothing_in_an_answer() {
    for character in (' '..=char::MAX).filter(|character| !character.is_control()) {
        for (before, after) in [("م", ""), ("A", "A")] {
            let written = format!("{before}{character}{after}");
            let bare = format!("{before}{after}");
            let shows_nothing =
                [text::as_seen(&written), as_seen(&written)].map(|seen| seen == bare);
            let directs = matches!(
                character,
                '\u{61C}'
                    | '\u{200E}'
                    | '\u{200F}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2066}'..='\u{2069}'
            );
            // A mark of direction stays within a name.
            if !directs || after.is_empty() {
                assert_eq!(shows_nothing[0], shows_nothing[1], "{written:?}");
            }
        }
    }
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
