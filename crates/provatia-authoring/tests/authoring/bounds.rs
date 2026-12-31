//! The most that a question may state of a thing: so much is taken, and one
//! more is refused at its member, and keeps an item from being a question.

use provatia_authoring::questions::choices::AnswerOption;
use provatia_authoring::questions::gaps::{Filled, Gaps};
use provatia_authoring::questions::passage::Passage;
use provatia_authoring::questions::pictures::Shape;
use provatia_authoring::questions::typed::Accepted;
use provatia_authoring::questions::{Answers, Obstacle, Question};
use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_runtime::ItemContent;
use serde_json::{Value, json};

use crate::refused::{assert_refused, of_kind, options, request};
use crate::support::{identifier, stated_passage, stated_question};

/// The most of a thing, the request that states so many of it, the members at
/// which one more is refused, and what an item with one more has too many of,
/// unless its author can shorten it.
type Bound = (
    usize,
    fn(usize) -> Value,
    &'static [&'static str],
    Option<&'static str>,
);

async fn assert_bounds(bounds: &[Bound]) {
    for (most, stating, expected, things) in bounds {
        let taken = stated_question(&stating(*most)).await;
        assert_refused(&[(stating(most + 1), *expected)]).await;
        let mut question = taken.unwrap_or_else(|faults| panic!("{most}: {faults:?}"));
        if let Some(things) = *things {
            add_another(&mut question, things);
            let document = question.document(&identifier("q1"));
            let too_many = Obstacle::TooMany {
                things,
                most: *most,
            };
            assert_eq!(Question::read(&document), Err(vec![too_many]), "{document}");
        }
    }
}

/// A word with the help `another`.
const HELPED: &str = "<span data-catalog-idref=\"another\">Mars</span>";

/// Adds to `list` one like its first, but for its identifier.
fn double<T: Clone>(list: &mut Vec<T>, id: fn(&mut T) -> &mut Identifier) {
    let mut another = list[0].clone();
    *id(&mut another) = identifier("another");
    list.push(another);
}

/// Adds another of `things` to `question`.
fn add_another(question: &mut Question, things: &str) {
    let option: fn(&mut AnswerOption) -> &mut Identifier = |option| &mut option.id;
    let mut span = None;
    match (things, &mut question.answers) {
        ("words with help", _) => {
            span = Some(HELPED);
            double(&mut question.common.help, |help| &mut help.id);
        }
        ("translations of the same words", _) => {
            let translations = &mut question.common.help[0].translations;
            translations.push(translations[0].clone());
            translations[0].language = "id".parse().expect("a language");
        }
        ("settings of the look", _) => {
            let kept = &mut question.asked.look.kept;
            kept.push("data-another=1".parse().expect("a setting"));
        }
        ("options", Answers::OneAnswer(one)) => {
            double(&mut one.options, |scored| &mut scored.option.id);
        }
        ("options", Answers::SeveralAnswers(several)) => double(&mut several.options, option),
        ("options", Answers::Parts(parts)) => {
            let Answers::SeveralAnswers(several) = &mut parts.parts[0].answers else {
                panic!("options: {parts:?}")
            };
            double(&mut several.options, option);
        }
        ("statements", Answers::Statements(statements)) => {
            double(&mut statements.statements, |it| &mut it.statement.id);
        }
        ("columns", Answers::Statements(statements)) => {
            double(&mut statements.columns, |it| &mut it.column.id);
        }
        ("accepted answers", Answers::Typed(typed)) => match &mut typed.accepted {
            Accepted::Number(numbers) => numbers.push("-1".parse().expect("a number")),
            Accepted::Text(texts) => texts.push("another".to_owned()),
        },
        ("characters of an accepted answer", Answers::Typed(typed)) => {
            typed.accepted = Accepted::Text(vec!["a".repeat(201)]);
        }
        ("digits of accepted numbers", Answers::Gaps(gaps)) => {
            let Filled::Typed { gaps, .. } = &mut gaps.filled else {
                panic!("typed: {gaps:?}")
            };
            let Accepted::Number(numbers) = &mut gaps[0].accepted else {
                panic!("numbers: {gaps:?}")
            };
            numbers.push("-1".parse().expect("a number"));
        }
        ("ways to write accepted texts", Answers::Gaps(gaps)) => {
            let Filled::Typed { gaps, .. } = &mut gaps.filled else {
                panic!("typed: {gaps:?}")
            };
            let Some(Accepted::Text(texts)) = gaps.last_mut().map(|gap| &mut gap.accepted) else {
                panic!("texts: {gaps:?}")
            };
            texts.push("another?".to_owned());
        }
        ("choices of a gap", Answers::Gaps(gaps)) => {
            let Filled::FromList { gaps } = &mut gaps.filled else {
                panic!("lists: {gaps:?}")
            };
            double(&mut gaps[0].choices, option);
        }
        ("gaps", Answers::Gaps(gaps)) => {
            span = Some("<span id=\"another\"/>");
            match &mut gaps.filled {
                Filled::FromList { gaps } => double(gaps, |gap| &mut gap.id),
                Filled::FromBank { gaps, .. } => double(gaps, |gap| &mut gap.id),
                Filled::Typed { gaps, .. } => double(gaps, |gap| &mut gap.id),
            }
        }
        ("words of the bank", answers) => {
            let bank = match answers {
                Answers::Labels(labels) => &mut labels.bank,
                Answers::Gaps(Gaps {
                    filled: Filled::FromBank { bank, .. },
                    ..
                }) => bank,
                answers => panic!("a bank: {answers:?}"),
            };
            double(bank, |word| &mut word.word.id);
        }
        ("words to mark", _) => span = Some("<span id=\"another\">Mars</span>"),
        ("places", Answers::Places(places)) => double(&mut places.places, |place| &mut place.id),
        ("places", Answers::Labels(labels)) => {
            double(&mut labels.places, |labelled| &mut labelled.place.id);
        }
        ("corners of a place", Answers::Places(places)) => {
            let corners = (0..101).map(|at| [at, at % 2]).collect();
            places.places[0].shape = Shape::Outline { corners };
        }
        ("parts", Answers::Parts(parts)) => double(&mut parts.parts, |part| &mut part.id),
        (things, answers) => panic!("{things} of {answers:?}"),
    }
    if let Some(span) = span {
        let text = format!("{}<p>{span}</p>", question.asked.text);
        question.asked.text = text.parse().expect("a text");
    }
}

/// What `stating` states of each number below `count`.
fn each<T>(count: usize, stating: fn(usize) -> T) -> Vec<T> {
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

/// A question of `count` labels, each the first of `words` words.
fn labels(count: usize, words: usize) -> Value {
    let label = |at| {
        let mut place = place(at, "Java", 3);
        place["right"] = json!("O0");
        place
    };
    let mut labels = on_a_map(&each(count, label));
    labels["kind"] = json!("labels");
    labels["bank"] = json!(options(words));
    labels.as_object_mut().expect("an object").remove("right");
    labels
}

/// A question of `count` statements, each right in the first of `columns`
/// columns.
fn statements(count: usize, columns: usize, as_pairs: bool) -> Value {
    let statement = |at| {
        let text = format!("Planet {at} is red.");
        json!({ "id": format!("S{at}"), "text": text, "right": ["O0"] })
    };
    let members = json!({
        "statements": each(count, statement), "columns": options(columns), "as_pairs": as_pairs,
    });
    of_kind("statements", &members)
}

/// A question that accepts `accepted`, each a number or a text, as `answer`
/// says.
fn typed(answer: &str, accepted: &[String]) -> Value {
    of_kind("typed", &json!({ "answer": answer, "accepted": accepted }))
}

/// A question of `count` gaps, each with the members `gap`, filled as
/// `filled` says.
fn gaps(count: usize, gap: &Value, filled: &str) -> Value {
    let stating = |at: usize| {
        let mut stated = gap.clone();
        stated["id"] = json!(format!("w{at}"));
        stated
    };
    let text = words(count, "id").replace("Mars", "");
    let members = json!({
        "text": format!("<p>Fill in:</p>{text}"),
        "filled": filled, "gaps": (0..count).map(stating).collect::<Vec<_>>(),
    });
    of_kind("gaps", &members)
}

/// A question of 50 gaps that accepts numbers of `digits` digits together, some
/// 40 in each gap: `0.5`, and as many whole numbers of 7 digits as that leaves.
fn gaps_of_digits(digits: usize) -> Value {
    let mut question = gaps(50, &json!({ "answer": "number" }), "typed");
    for at in 0..50 {
        let mut left = digits / 50 + usize::from(at < digits % 50) - 2;
        let mut accepted = vec!["0.5".to_owned()];
        while left > 0 {
            let length = left.min(7);
            accepted.push(format!("-{}", accepted.len().to_string().repeat(length)));
            left -= length;
        }
        question["gaps"][at]["accepted"] = json!(accepted);
    }
    question
}

/// A question of gaps whose accepted texts have `ways` to write them together:
/// 56 where one has a hyphen and an apostrophe, and 1 where it has neither, nor
/// a letter or a digit at its end.
fn gaps_of_ways(ways: usize) -> Value {
    let marked = (0..ways / 56).map(|at| format!("a-b'c {at}"));
    let plain = (0..ways % 56).map(|at| format!("Mars {at}?"));
    let texts: Vec<_> = marked.chain(plain).collect();
    let texts: Vec<_> = texts.chunks(20).collect();
    let mut question = gaps(texts.len(), &json!({ "answer": "text" }), "typed");
    for (at, texts) in texts.into_iter().enumerate() {
        question["gaps"][at]["accepted"] = json!(texts);
    }
    question
}

/// A question of `count` gaps, each with a list of `choices`.
fn listed(count: usize, choices: usize) -> Value {
    let gap = json!({ "choices": options(choices), "right": "O0" });
    gaps(count, &gap, "from_list")
}

/// A question of `count` gaps, filled from a bank of `words`.
fn banked(count: usize, words: usize) -> Value {
    let mut banked = gaps(count, &json!({ "right": "O0" }), "from_bank");
    banked["bank"] = json!(options(words));
    banked
}

/// The members of a text of `count` words with help, and of their help.
fn helped(count: usize) -> Value {
    let help = |at| json!({ "id": format!("w{at}"), "explanation": "<p>A planet</p>" });
    json!({ "text": words(count, "data-catalog-idref"), "help": each(count, help) })
}

/// The part `at` of a question.
fn part(at: usize) -> Value {
    json!({
        "id": format!("p{at}"), "kind": "typed", "text": "<p>What?</p>",
        "answer": "text", "accepted": ["Mars"],
    })
}

/// platform/questions#More options than a question can state
#[tokio::test]
async fn as_many_answers_as_a_question_may_state_are_taken_and_one_more_is_refused() {
    let bounds: [Bound; 10] = [
        (
            20,
            |most| request(&json!({ "options": options(most), "right": "O0" })),
            &["/options"],
            Some("options"),
        ),
        (
            20,
            |most| {
                let members = json!({ "options": options(most), "right": ["O0"] });
                of_kind("several_answers", &members)
            },
            &["/options"],
            Some("options"),
        ),
        (
            20,
            |most| statements(most, 2, true),
            &["/statements"],
            Some("statements"),
        ),
        (
            20,
            |most| statements(1, most, true),
            &["/columns"],
            Some("columns"),
        ),
        (
            5,
            |most| statements(1, most, false),
            &["/columns"],
            Some("columns"),
        ),
        (
            20,
            |most| typed("text", &each(most, |at| format!("Mars {at}"))),
            &["/accepted"],
            Some("accepted answers"),
        ),
        (
            20,
            |most| typed("number", &each(most, |at| at.to_string())),
            &["/accepted"],
            Some("accepted answers"),
        ),
        (
            200,
            |most| typed("text", &["a".repeat(most)]),
            &["/accepted/0"],
            Some("characters of an accepted answer"),
        ),
        (
            30,
            |most| typed("number", &[format!("0.{}", "1".repeat(most - 2))]),
            &["/accepted/0"],
            None,
        ),
        (
            15,
            |most| typed("number", &["1".repeat(most)]),
            &["/accepted/0"],
            None,
        ),
    ];
    assert_bounds(&bounds).await;
}

/// platform/questions#Every word of a transcript to mark
/// platform/questions#More ways than an item lists
#[tokio::test]
async fn as_many_places_as_a_question_may_have_are_taken_and_one_more_is_refused() {
    let gaps: [Bound; 7] = [
        (
            2_000,
            gaps_of_digits,
            &["/text"],
            Some("digits of accepted numbers"),
        ),
        (
            10_000,
            gaps_of_ways,
            &["/text"],
            Some("ways to write accepted texts"),
        ),
        (
            50,
            |most| listed(most, 2),
            &["/text", "/gaps"],
            Some("gaps"),
        ),
        (
            20,
            |most| listed(1, most),
            &["/gaps/0/choices"],
            Some("choices of a gap"),
        ),
        (
            50,
            |most| banked(most, 2),
            &["/text", "/gaps"],
            Some("gaps"),
        ),
        (
            40,
            |most| banked(1, most),
            &["/bank"],
            Some("words of the bank"),
        ),
        (
            50,
            |most| {
                let gap = json!({ "answer": "text", "accepted": ["Mars"] });
                gaps(most, &gap, "typed")
            },
            &["/text", "/gaps"],
            Some("gaps"),
        ),
    ];
    assert_bounds(&gaps).await;
    let others: [Bound; 7] = [
        (
            300,
            |most| {
                let members = json!({ "text": words(most, "id"), "right": ["w0"] });
                of_kind("words", &members)
            },
            &["/text"],
            Some("words to mark"),
        ),
        (
            50,
            |most| on_a_map(&each(most, |at| place(at, "Java", 3))),
            &["/places"],
            Some("places"),
        ),
        (
            100,
            |most| on_a_map(&[place(0, "Java", most)]),
            &["/places/0/corners"],
            Some("corners of a place"),
        ),
        (50, |most| labels(most, 2), &["/places"], Some("places")),
        (
            40,
            |most| labels(1, most),
            &["/bank"],
            Some("words of the bank"),
        ),
        (
            20,
            |most| of_kind("parts", &json!({ "parts": each(most, part) })),
            &["/parts"],
            Some("parts"),
        ),
        (
            20,
            |most| {
                let several = json!({
                    "id": "p1", "kind": "several_answers", "text": "<p>Which?</p>",
                    "options": options(most), "right": ["O0"],
                });
                of_kind("parts", &json!({ "parts": [several, part(0)] }))
            },
            &["/parts/0/options"],
            Some("options"),
        ),
    ];
    assert_bounds(&others).await;
}

/// platform/questions#Numbers of more digits than an item compares
#[tokio::test]
async fn an_item_of_as_many_digits_as_its_numbers_may_have_runs() {
    let question = stated_question(&gaps_of_digits(2_000)).await;
    let document = question.expect("a question").document(&identifier("q1"));
    let item = AssessmentItem::read(&document).expect("an item");
    assert_eq!(ItemContent::new(item).err(), None);
}

#[tokio::test]
async fn as_much_as_a_question_may_state_beside_its_answers_is_taken_and_no_more() {
    let bounds: [Bound; 8] = [
        (
            200,
            |most| request(&json!({ "title": "a".repeat(most) })),
            &["/title"],
            None,
        ),
        (
            999,
            |most| request(&json!({ "questions": most })),
            &["/questions"],
            None,
        ),
        (
            200,
            |most| {
                let choose = json!({ "greatest": 1, "text": "a".repeat(most) });
                let members = json!({ "options": options(2), "right": ["O0"], "choose": choose });
                of_kind("several_answers", &members)
            },
            &["/choose/text"],
            None,
        ),
        (
            600,
            |most| {
                let members = json!({ "prepare_seconds": most, "speak_seconds": most });
                of_kind("spoken", &members)
            },
            &["/prepare_seconds", "/speak_seconds"],
            None,
        ),
        (
            200,
            |most| on_a_map(&[place(0, &"a".repeat(most), 3)]),
            &["/places/0/name"],
            None,
        ),
        (
            20,
            |most| {
                let kept = each(most, |at| json!(format!("data-a{at}=1")));
                request(&json!({ "look": { "kept": kept } }))
            },
            &["/look/kept"],
            Some("settings of the look"),
        ),
        (
            50,
            |most| request(&helped(most)),
            &["/help"],
            Some("words with help"),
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
            Some("translations of the same words"),
        ),
    ];
    assert_bounds(&bounds).await;
}

#[tokio::test]
async fn a_stimulus_with_more_help_than_a_passage_states_is_read_as_none() {
    let mut stated = helped(50);
    stated["title"] = json!("Mars");
    stated["language"] = json!("en");
    let mut passage = stated_passage(&stated).await.expect("a passage");
    double(&mut passage.help, |help| &mut help.id);
    let text = format!("{}<p>{HELPED}</p>", passage.text);
    passage.text = text.parse().expect("a text");
    let too_many = Obstacle::TooMany {
        things: "words with help",
        most: 50,
    };
    let read = Passage::read(&passage.document(&identifier("mars")));
    assert_eq!(read, Err(vec![too_many]));
}
