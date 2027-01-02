//! The scores the library gives the answers to a question, by the document
//! written of it.

use std::collections::{BTreeMap, BTreeSet};

use provatia_authoring::questions::bank::BankWord;
use provatia_authoring::questions::choices::{HowMany, PointsFor, ScoredOption};
use provatia_authoring::questions::gaps::{BankGap, Filled, Gaps, ListGap, TypedGap};
use provatia_authoring::questions::labels::{LabelledPlace, Labels};
use provatia_authoring::questions::look::Look;
use provatia_authoring::questions::one_answer::OneAnswer;
use provatia_authoring::questions::parts::{Part, Parts};
use provatia_authoring::questions::places::Places;
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::several_answers::SeveralAnswers;
use provatia_authoring::questions::statements::{Statement, Statements};
use provatia_authoring::questions::texts::Text;
use provatia_authoring::questions::typed::{Accepted, Typed};
use provatia_authoring::questions::words::Words;
use provatia_authoring::questions::{Answers, Asked, Common, Question};
use provatia_conformance::score_by;
use provatia_qti::{Identifier, Pair, Single, VariableValue};

use crate::support::{
    answer_option, column, identifier, picture, points, question, three, three_places,
};

/// The score of `question` for `responses`, by their variables.
fn score(question: &Question, responses: BTreeMap<Identifier, VariableValue>) -> f64 {
    score_by(&question.document(&identifier("q1")), responses).expect("the response is taken")
}

/// The choice of the options `chosen` of several.
pub(crate) fn several(chosen: &[&str]) -> VariableValue {
    let chosen = chosen.iter().map(|id| Single::Identifier(identifier(id)));
    VariableValue::Multiple(chosen.collect())
}

/// The choice of the option `chosen`.
fn one(chosen: &str) -> VariableValue {
    VariableValue::Single(Single::Identifier(identifier(chosen)))
}

/// The text `typed`.
pub(crate) fn text(typed: &str) -> VariableValue {
    VariableValue::Single(Single::String(typed.to_owned()))
}

/// Checks that `question` scores each response as given, also once it has
/// an explanation, with which its document says it in another way.
pub(crate) fn assert_scores(question: &Question, expected: &[(VariableValue, f64)]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|(value, score)| (vec![("RESPONSE", value.clone())], *score))
        .collect();
    assert_scores_of(question, &expected);
}

/// The same for responses of several variables.
fn assert_scores_of(question: &Question, expected: &[(Vec<(&str, VariableValue)>, f64)]) {
    let explained = Question {
        common: Common {
            explanation: Some("<p>Iron oxide.</p>".parse().expect("a text")),
            ..question.common.clone()
        },
        asked: question.asked.clone(),
        answers: question.answers.clone(),
    };
    for question in [question, &explained] {
        for (response, expected) in expected {
            let named = response.iter().cloned();
            let scored = score(
                question,
                named
                    .map(|(name, value)| (identifier(name), value))
                    .collect(),
            );
            assert!(
                (scored - expected).abs() < f64::EPSILON,
                "{response:?} scored {scored}, not {expected}, by {}",
                question.document(&identifier("q1"))
            );
        }
    }
}

/// platform/questions#Wrong answer that costs a point
/// platform/questions#Points of each option
#[test]
fn one_right_answer_is_scored_as_the_question_states() {
    let options = |own: [Option<&str>; 5]| -> Vec<ScoredOption> {
        let ids = ["A", "B", "C", "D", "E"].into_iter().zip(own);
        ids.map(|(id, own)| ScoredOption {
            option: answer_option(id, "Mars"),
            points: own.map(points),
        })
        .collect()
    };
    let answers = |options, cost: &str| {
        Answers::OneAnswer(OneAnswer {
            options,
            right: identifier("B"),
            wrong_costs: points(cost),
        })
    };
    let plain = question(Some(Points::ONE), answers(options([None; 5]), "0"));
    assert_scores(
        &plain,
        &[(one("B"), 1.0), (one("A"), 0.0), (VariableValue::Null, 0.0)],
    );
    let costly = question(Some(points("4")), answers(options([None; 5]), "1"));
    assert_scores(
        &costly,
        &[
            (one("B"), 4.0),
            (one("A"), -1.0),
            (VariableValue::Null, 0.0),
        ],
    );
    let own = options(["5", "4", "3", "2", "1"].map(Some));
    let own = question(None, answers(own, "0"));
    assert_scores(
        &own,
        &[(one("C"), 3.0), (one("A"), 5.0), (VariableValue::Null, 0.0)],
    );
    let document = own.document(&identifier("q1"));
    assert!(document.contains("normal-maximum=\"5\""), "{document}");
}

/// platform/questions#Several right options
/// platform/questions#Points for each right option
#[test]
fn several_right_answers_are_scored_together_or_each() {
    let answers = |points_for| {
        let options = ["A", "B", "C", "D"].map(|id| answer_option(id, "Mars"));
        let answers = SeveralAnswers {
            options: options.to_vec(),
            right: vec![identifier("A"), identifier("C")],
            points_for,
            choose: HowMany::default(),
        };
        question(Some(Points::ONE), Answers::SeveralAnswers(answers))
    };
    let responses = [
        several(&["C"]),
        several(&["C", "A"]),
        several(&["A", "C", "D"]),
        several(&["A", "B", "C", "D"]),
        VariableValue::Null,
    ];
    let scored = |scores: [f64; 5]| {
        responses
            .clone()
            .into_iter()
            .zip(scores)
            .collect::<Vec<_>>()
    };
    assert_scores(&answers(PointsFor::All), &scored([0.0, 1.0, 0.0, 0.0, 0.0]));
    assert_scores(
        &answers(PointsFor::Each),
        &scored([1.0, 2.0, 1.0, 0.0, 0.0]),
    );
}

/// platform/questions#Statements
#[test]
fn statements_are_scored_together_or_each() {
    let answers = |points_for| {
        let statements = [("S1", "T"), ("S2", "F"), ("S3", "T")];
        let answers = Statements {
            statements: statements
                .map(|(id, right)| Statement {
                    statement: answer_option(id, "Mars is red."),
                    right: vec![identifier(right)],
                })
                .to_vec(),
            columns: [("T", "True"), ("F", "False")]
                .map(|(id, text)| column(id, text, None))
                .to_vec(),
            as_pairs: false,
            points_for,
            choose: HowMany::default(),
        };
        question(Some(points("0.1")), Answers::Statements(answers))
    };
    let right = pairs(&[("S3", "T"), ("S1", "T"), ("S2", "F")]);
    let wrong = pairs(&[("S1", "T"), ("S2", "T"), ("S3", "T")]);
    let scored = |right_score, wrong_score| {
        [
            (right.clone(), right_score),
            (wrong.clone(), wrong_score),
            (VariableValue::Null, 0.0),
        ]
    };
    assert_scores(&answers(PointsFor::All), &scored(0.1, 0.0));
    assert_scores(&answers(PointsFor::Each), &scored(0.3, 0.2));
}

/// The question of 2 points whose one answer is typed, of which a wrong one
/// costs `cost`.
fn typed(accepted: Accepted, cost: &str) -> Question {
    let answers = Typed {
        accepted,
        wrong_costs: points(cost),
    };
    question(Some(points("2")), Answers::Typed(answers))
}

/// Each of `numbers`, accepted.
fn numbers(numbers: &[&str]) -> Accepted {
    let numbers = numbers.iter().map(|text| text.parse().expect("a number"));
    Accepted::Number(numbers.collect())
}

/// platform/questions#Typed text
#[test]
fn a_typed_text_is_scored_by_its_letters() {
    let texts = ["Olympus Mons", "Mons Olympus"].map(ToOwned::to_owned);
    assert_scores(
        &typed(Accepted::Text(texts.to_vec()), "0.5"),
        &[
            (text("olympus mons"), 2.0),
            (text("MONS OLYMPUS"), 2.0),
            (text("Olympus"), -0.5),
            (VariableValue::Null, 0.0),
        ],
    );
}

/// platform/questions#Number as Indonesian writes it
/// platform/questions#Number in full width
/// platform/questions#Arabic mark of thousands
/// platform/questions#Whole number beside one with decimals
/// platform/questions#Zero beside a number with decimals
/// platform/questions#Space after the sign
#[test]
fn a_typed_number_with_decimals_is_scored_by_its_value() {
    assert_scores(
        &typed(numbers(&["3.5", "-4"]), "1"),
        &[
            (text("3.5"), 2.0),
            (text(" 3,5 "), 2.0),
            (text("+03.50"), 2.0),
            (text("-4,0"), 2.0),
            (text("−4"), 2.0),
            (text("4"), -1.0),
            (text("35"), -1.0),
            (text("3.5.0"), -1.0),
            (VariableValue::Null, 0.0),
        ],
    );
    assert_scores(
        &typed(numbers(&["0.5"]), "0"),
        &[(text(",5"), 2.0), (text("0.5"), 2.0), (text("5"), 0.0)],
    );
    assert_scores(
        &typed(numbers(&["1384.74", "-20500.125"]), "0"),
        &[
            (text("1.384,74"), 2.0),
            (text("1,384.74"), 2.0),
            (text("1 384,740"), 2.0),
            (text("1384.740"), 2.0),
            (text("-20.500,125"), 2.0),
            (text("１３８４．７４"), 2.0),
            (text("１，３８４．７４"), 2.0),
            (text("١٣٨٤٫٧٤"), 2.0),
            (text("١٬٣٨٤٫٧٤"), 2.0),
            (text("۱۳۸۴٫۷۴"), 2.0),
            (text("＋１３８４．７４"), 2.0),
            (text("－２０５００．１２５"), 2.0),
            (text("１３８４．７５"), 0.0),
            (text("1.384.740"), 0.0),
            (text("1,384,740"), 0.0),
            (text("13.84,74"), 0.0),
        ],
    );
    assert_scores(
        &typed(numbers(&["3000000", "1384", "2.5"]), "0"),
        &[
            (text("3000000"), 2.0),
            (text("3.000.000"), 2.0),
            (text("3,000,000.00"), 2.0),
            (text("3 000 000"), 2.0),
            (text("1 384"), 2.0),
            (text("1.384,0"), 2.0),
            (text("1.384"), 0.0),
            (text("1,384"), 0.0),
            (text("3.000000"), 0.0),
            (text("3.000,000"), 0.0),
            (text("３．０００．０００"), 2.0),
            (text("٣٬٠٠٠٬٠٠٠"), 2.0),
            (text("١٬٣٨٤"), 2.0),
            (text("٢٬٥"), 0.0),
            (text("30.00.000"), 0.0),
        ],
    );
    assert_scores(
        &typed(numbers(&["1.384", "1.5"]), "0"),
        &[
            (text("١٫٣٨٤"), 2.0),
            (text("١٬٣٨٤"), 0.0),
            (text("١٬٣٨٤٫٠"), 0.0),
        ],
    );
    assert_scores(
        &typed(numbers(&["0", "-2.5"]), "0"),
        &[
            (text("0"), 2.0),
            (text("-0"), 2.0),
            (text("+0,00"), 2.0),
            (text(" .0 "), 2.0),
            (text("−,00"), 2.0),
            (text("00."), 2.0),
            (text("–2,5"), 2.0),
            (text("- 2,5"), 2.0),
            (text(" −  2.50"), 2.0),
            (text("- 0"), 2.0),
            (text("+ 2,5"), 0.0),
            (text("- - 2,5"), 0.0),
            (text("－０"), 2.0),
            (text("٠٫٠"), 2.0),
            (text("．"), 0.0),
            (text("."), 0.0),
            (text("-"), 0.0),
            (text("0.01"), 0.0),
            (text("0.0.0"), 0.0),
        ],
    );
}

/// platform/questions#Number that the player gives
#[test]
fn each_number_that_the_player_gives_is_scored_by_its_value() {
    let stated: Vec<BTreeMap<String, Option<String>>> =
        serde_json::from_str(include_str!("../numbers.json")).expect("the numbers typed");
    let given: Vec<_> = stated
        .iter()
        .filter_map(|row| Some((row["typed"].as_deref()?, row["number"].as_deref()?)))
        .collect();
    let accepted: BTreeSet<_> = given.iter().map(|(_, number)| *number).collect();
    for accepted in accepted {
        // The second has decimals, so that the text is compared, and is
        // none of those typed.
        let question = typed(numbers(&[accepted, "0.125"]), "0");
        let expected = given
            .iter()
            .map(|(typed, number)| (text(typed), if *number == accepted { 2.0 } else { 0.0 }));
        assert_scores(&question, &expected.collect::<Vec<_>>());
    }
}

/// platform/questions#Whole number of thousands of millions
#[test]
fn a_typed_whole_number_is_scored_by_its_value() {
    let whole = |number| VariableValue::Single(Single::Integer(number));
    let accepted = typed(numbers(&["42"]), "0");
    assert_scores(
        &accepted,
        &[
            (whole(42), 2.0),
            (whole(4), 0.0),
            (VariableValue::Null, 0.0),
        ],
    );
    for accepted in ["3000000000", "-999999999999999"] {
        let number: i64 = accepted.parse().expect("a whole number");
        assert_scores(
            &typed(numbers(&[accepted]), "0"),
            &[(whole(number), 2.0), (whole(3), 0.0)],
        );
    }
    let accepted = typed(numbers(&["42", "43"]), "1");
    assert_scores(
        &accepted,
        &[
            (whole(43), 2.0),
            (whole(4), -1.0),
            (VariableValue::Null, 0.0),
        ],
    );
}

/// The pairs `chosen`, each from the first to the second.
fn pairs(chosen: &[(&str, &str)]) -> VariableValue {
    let pairs = chosen.iter().map(|(first, second)| {
        Single::DirectedPair(Pair {
            first: identifier(first),
            second: identifier(second),
        })
    });
    VariableValue::Multiple(pairs.collect())
}

/// The question of `answers` whose text is `text`.
fn question_of(text: &str, points: Option<Points>, answers: Answers) -> Question {
    let mut question = question(points, answers);
    question.asked.text = text.parse().expect("a text");
    question
}

/// platform/questions#Countries and capitals
#[test]
fn pairs_are_right_with_every_right_column_and_each_column_is_taken_as_often_as_stated() {
    let of = |rights: [Vec<&str>; 3], points_for| {
        let statements = ["ID", "JP", "KR"].into_iter().zip(rights);
        let statements = statements.map(|(id, right)| Statement {
            statement: answer_option(id, "A country"),
            right: right.into_iter().map(identifier).collect(),
        });
        let answers = Statements {
            statements: statements.collect(),
            columns: ["C1", "C2", "C3", "C4", "C5"]
                .map(|id| column(id, "A city", Some(1)))
                .to_vec(),
            as_pairs: true,
            points_for,
            choose: HowMany::default(),
        };
        question(Some(Points::ONE), Answers::Statements(answers))
    };
    let capitals = of([vec!["C1"], vec!["C2"], vec!["C3"]], PointsFor::All);
    assert_scores(
        &capitals,
        &[
            (pairs(&[("JP", "C2"), ("KR", "C3"), ("ID", "C1")]), 1.0),
            (pairs(&[("JP", "C2"), ("KR", "C4"), ("ID", "C1")]), 0.0),
        ],
    );
    let document = capitals.document(&identifier("q1"));
    assert!(!document.contains("qti-match-tabular"), "{document}");
    assert!(
        document.contains("identifier=\"C5\" match-max=\"1\""),
        "{document}"
    );
    let several = of([vec!["C1", "C4"], vec!["C2"], vec!["C3"]], PointsFor::Each);
    assert_scores(
        &several,
        &[
            (pairs(&[("ID", "C1"), ("ID", "C4"), ("JP", "C2")]), 3.0),
            (pairs(&[("ID", "C1"), ("ID", "C5")]), 0.0),
        ],
    );
}

/// The gaps `g1` to `g3` in a text.
const THREE_GAPS: &str =
    "<p>It <span id=\"g1\"/>, they <span id=\"g2\"/>, we <span id=\"g3\"/>.</p>";

/// platform/questions#List in a gap
#[test]
fn gaps_of_a_list_or_typed_give_points_together_or_each() {
    let lists = |points_for| {
        let gap = |(id, right): (&str, &str)| ListGap {
            id: identifier(id),
            choices: [("is", "is"), ("are", "are"), ("were", "were")]
                .map(|(id, text)| answer_option(id, text))
                .to_vec(),
            right: identifier(right),
        };
        let gaps = [("g1", "is"), ("g2", "are"), ("g3", "were")].map(gap);
        let filled = Filled::FromList {
            gaps: gaps.to_vec(),
        };
        question_of(
            THREE_GAPS,
            Some(points("0.1")),
            Answers::Gaps(Gaps { filled, points_for }),
        )
    };
    let two = vec![("g1", one("is")), ("g2", one("are")), ("g3", one("are"))];
    let three = vec![("g1", one("is")), ("g2", one("are")), ("g3", one("were"))];
    let first = vec![("g1", one("is"))];
    let scored = |scores: [f64; 3]| {
        let responses = [two.clone(), three.clone(), first.clone()];
        responses.into_iter().zip(scores).collect::<Vec<_>>()
    };
    assert_scores_of(&lists(PointsFor::Each), &scored([0.2, 0.3, 0.1]));
    assert_scores_of(&lists(PointsFor::All), &scored([0.0, 0.1, 0.0]));

    let typed = |points_for| {
        let gap = |id: &str, accepted: &[&str], number: bool| TypedGap {
            id: identifier(id),
            accepted: if number {
                let numbers = accepted.iter().map(|text| text.parse().expect("a number"));
                Accepted::Number(numbers.collect())
            } else {
                Accepted::Text(accepted.iter().map(ToString::to_string).collect())
            },
            width: Some(10),
        };
        let filled = Filled::Typed {
            gaps: vec![
                gap("g1", &["Mars", "The Mars"], false),
                gap("g2", &["3.5"], true),
                gap("g3", &["7"], true),
            ],
            dashes: false,
        };
        let answers = Gaps { filled, points_for };
        question_of(THREE_GAPS, Some(points("2")), Answers::Gaps(answers))
    };
    let document = typed(PointsFor::Each).document(&identifier("q1"));
    assert_eq!(document.matches("data-takes=\"number\"").count(), 1);
    let whole = |number| VariableValue::Single(Single::Integer(number));
    let right = vec![
        ("g1", text("the mars")),
        ("g2", text("3,5")),
        ("g3", whole(7)),
    ];
    let wrong = vec![("g1", text("venus")), ("g2", text("3.5")), ("g3", whole(7))];
    let expected = |right_score, wrong_score| {
        [
            (right.clone(), right_score),
            (wrong.clone(), wrong_score),
            (Vec::new(), 0.0),
        ]
    };
    assert_scores_of(&typed(PointsFor::Each), &expected(6.0, 4.0));
    assert_scores_of(&typed(PointsFor::All), &expected(2.0, 0.0));
}

/// platform/questions#Answer with a unit in a field for a number
/// platform/questions#Imported number whose field does not say so
#[test]
fn the_field_of_a_number_that_is_compared_as_a_text_says_that_it_takes_a_number() {
    let field = |accepted: Accepted| {
        let document = typed(accepted, "0").document(&identifier("q1"));
        let (_, field) = document
            .split_once("<qti-text-entry-interaction")
            .expect("a field");
        field.split_once("/>").expect("its end").0.to_owned()
    };
    let bound = " response-identifier=\"RESPONSE\"";
    let takes_number = format!("{bound} data-takes=\"number\"");
    assert_eq!(field(numbers(&["2.5"])), takes_number);
    assert_eq!(field(numbers(&["1500", "2.5"])), takes_number);
    assert_eq!(field(numbers(&["1500", "2"])), bound);
    assert_eq!(field(Accepted::Text(vec!["2.5".to_owned()])), bound);

    let question = typed(numbers(&["2.5"]), "0");
    let document = question.document(&identifier("q1"));
    let unsaid = document.replace(" data-takes=\"number\"", "");
    assert_ne!(unsaid, document);
    assert_eq!(Question::read(&unsaid), Ok(question));
}

/// platform/questions#Letters missing from a word
#[test]
fn gaps_show_a_dash_for_each_missing_character_all_or_none() {
    let gap = |(id, answer, width): (&str, &str, u32)| TypedGap {
        id: identifier(id),
        accepted: Accepted::Text(vec![answer.to_owned()]),
        width: Some(width),
    };
    let filled = Filled::Typed {
        gaps: [("g1", "net", 3), ("g2", "d", 1)].map(gap).to_vec(),
        dashes: true,
    };
    let points_for = PointsFor::All;
    let question = question_of(
        "<p>The pla<span id=\"g1\"/> is re<span id=\"g2\"/>.</p>",
        None,
        Answers::Gaps(Gaps { filled, points_for }),
    );
    assert_scores_of(
        &question,
        &[
            (vec![("g1", text("net")), ("g2", text("d"))], 1.0),
            (vec![("g1", text("nes")), ("g2", text("d"))], 0.0),
        ],
    );
    let document = question.document(&identifier("q1"));
    let dashes = " data-length-hint=\"dashes\"";
    let of_first = format!("expected-length=\"3\"{dashes}");
    assert!(document.contains(&of_first), "{document}");
    for otherwise in [
        document.replace(&of_first, "expected-length=\"3\""),
        document.replace(&of_first, &format!("expected-length=\"21\"{dashes}")),
    ] {
        let refused = Question::read(&otherwise).expect_err("dashes of some gaps");
        assert_eq!(
            refused[0].to_string(),
            "data-length-hint of qti-text-entry-interaction is nothing a question of the assessment platform states so"
        );
    }
}

/// platform/questions#Words to put in gaps
/// platform/questions#Parts of a flower
#[test]
fn words_of_a_bank_are_right_in_their_own_gap_or_place() {
    let bank = ["W1", "W2", "W3", "W4", "W5"].map(|id| BankWord {
        word: answer_option(id, "A word"),
        uses: Some(1),
    });
    let gaps = |points_for| {
        let gaps = three("g").into_iter().zip(three("W"));
        let filled = Filled::FromBank {
            gaps: gaps.map(|(id, right)| BankGap { id, right }).collect(),
            bank: bank.to_vec(),
        };
        let answers = Gaps { filled, points_for };
        question_of(THREE_GAPS, Some(Points::ONE), Answers::Gaps(answers))
    };
    let labels = |points_for| {
        let places = three_places().into_iter().zip(three("W"));
        let answers = Labels {
            picture: picture(),
            places: places
                .map(|(place, right)| LabelledPlace { place, right })
                .collect(),
            bank: bank.to_vec(),
            points_for,
        };
        question(Some(Points::ONE), Answers::Labels(answers))
    };
    for (question, each, [first, second, third]) in [
        (gaps(PointsFor::All), false, ["g1", "g2", "g3"]),
        (gaps(PointsFor::Each), true, ["g1", "g2", "g3"]),
        (labels(PointsFor::All), false, ["p1", "p2", "p3"]),
        (labels(PointsFor::Each), true, ["p1", "p2", "p3"]),
    ] {
        let right = pairs(&[("W3", third), ("W1", first), ("W2", second)]);
        let exchanged = pairs(&[("W3", third), ("W2", first), ("W1", second)]);
        assert_scores(
            &question,
            &[
                (right, if each { 3.0 } else { 1.0 }),
                (exchanged, if each { 1.0 } else { 0.0 }),
                (VariableValue::Null, 0.0),
            ],
        );
    }
}

/// platform/questions#Choose two
#[test]
fn wrong_ones_take_nothing_away_where_the_question_says_so() {
    let choose = || HowMany {
        greatest: Some(2),
        ..HowMany::default()
    };
    let options = ["A", "B", "C", "D", "E"].map(|id| answer_option(id, "Mars"));
    let of_options = SeveralAnswers {
        options: options.to_vec(),
        right: ["A", "C"].map(identifier).to_vec(),
        points_for: PointsFor::EachRight,
        choose: choose(),
    };
    let of_options = question(Some(Points::ONE), Answers::SeveralAnswers(of_options));
    assert_scores(
        &of_options,
        &[
            (several(&["A", "C"]), 2.0),
            (several(&["A", "B"]), 1.0),
            (several(&["B", "D"]), 0.0),
            (VariableValue::Null, 0.0),
        ],
    );
    let document = of_options.document(&identifier("q1"));
    assert!(document.contains("normal-maximum=\"2\""), "{document}");

    let sentence = "<p><span id=\"w1\">She</span> <span id=\"w2\">have</span> \
                    <span id=\"w3\">never</span> flown.</p>";
    let of_words = Words {
        right: ["w1", "w3"].map(identifier).to_vec(),
        points_for: PointsFor::EachRight,
        choose: choose(),
    };
    assert_scores(
        &question_of(sentence, Some(Points::ONE), Answers::Words(of_words)),
        &[(several(&["w1", "w3"]), 2.0), (several(&["w1", "w2"]), 1.0)],
    );
    let of_places = Places {
        picture: picture(),
        places: three_places(),
        right: ["p1", "p3"].map(identifier).to_vec(),
        points_for: PointsFor::EachRight,
        choose: choose(),
    };
    assert_scores(
        &question(Some(Points::ONE), Answers::Places(of_places)),
        &[(several(&["p1", "p3"]), 2.0), (several(&["p1", "p2"]), 1.0)],
    );
}

/// platform/questions#Wrong word in a sentence
/// platform/questions#Country on a map
#[test]
fn marked_words_and_chosen_places_are_scored_as_options_are() {
    let sentence = "<p>Find it.</p><p><span id=\"w1\">She</span> <span id=\"w2\">have</span> \
                    <span id=\"w3\">never</span> <span id=\"w4\">flown</span>.</p>";
    let one_of_them = HowMany {
        greatest: Some(1),
        ..HowMany::default()
    };
    let words = |right: &[&str], points_for, choose| {
        let answers = Words {
            right: right.iter().copied().map(identifier).collect(),
            points_for,
            choose,
        };
        question_of(sentence, Some(Points::ONE), Answers::Words(answers))
    };
    let places = |right: &[&str], points_for, choose| {
        let answers = Places {
            picture: picture(),
            places: three_places(),
            right: right.iter().copied().map(identifier).collect(),
            points_for,
            choose,
        };
        question(Some(Points::ONE), Answers::Places(answers))
    };
    // With points for each too, one wrong answer takes away nothing.
    for points_for in [PointsFor::All, PointsFor::Each] {
        assert_scores(
            &words(&["w2"], points_for, one_of_them.clone()),
            &[(one("w2"), 1.0), (one("w1"), 0.0)],
        );
        assert_scores(
            &places(&["p2"], points_for, one_of_them.clone()),
            &[(one("p2"), 1.0), (one("p1"), 0.0)],
        );
    }
    let any = HowMany::default;
    let expected = |[first, second, third]: [&str; 3]| {
        [
            (several(&[first, third]), 2.0),
            (several(&[first, second]), 0.0),
            (several(&[first, second, third]), 1.0),
        ]
    };
    assert_scores(
        &words(&["w1", "w3"], PointsFor::Each, any()),
        &expected(["w1", "w2", "w3"]),
    );
    assert_scores(
        &places(&["p1", "p3"], PointsFor::Each, any()),
        &expected(["p1", "p2", "p3"]),
    );
}

/// platform/questions#Wrong part of a sentence and its correction
#[test]
fn parts_give_their_points_each_or_only_where_all_are_right() {
    let of = |whole: Option<Points>| {
        let points = |text: &str| whole.is_none().then(|| points(text));
        let words = Part {
            id: identifier("part"),
            asked: Asked {
                text:
                    "<p>Find it.</p><p><span id=\"w1\">She</span> <span id=\"w2\">have</span></p>"
                        .parse()
                        .expect("a text"),
                points: points("0.5"),
                look: Look::default(),
            },
            answers: Answers::Words(Words {
                right: vec![identifier("w2")],
                points_for: PointsFor::All,
                choose: HowMany {
                    greatest: Some(1),
                    ..HowMany::default()
                },
            }),
        };
        let correction = Part {
            id: identifier("correction"),
            asked: Asked {
                text: "Correct it.".parse().expect("a text"),
                points: points("2"),
                look: Look::default(),
            },
            answers: Answers::OneAnswer(OneAnswer {
                options: ["A", "B"]
                    .map(|id| ScoredOption {
                        option: answer_option(id, "has"),
                        points: None,
                    })
                    .to_vec(),
                right: identifier("B"),
                wrong_costs: points("1").unwrap_or(Points::ZERO),
            }),
        };
        let parts = Parts {
            parts: vec![words, correction],
        };
        let mut question = question(whole, Answers::Parts(parts));
        question.asked.text = Text::default();
        question
    };
    let both =
        |part: &str, correction: &str| vec![("part", one(part)), ("correction", one(correction))];
    let whole = of(Some(Points::ONE));
    assert_scores_of(
        &whole,
        &[
            (both("w2", "B"), 1.0),
            (both("w2", "A"), 0.0),
            (both("w1", "B"), 0.0),
            (Vec::new(), 0.0),
        ],
    );
    let each = of(None);
    assert_scores_of(
        &each,
        &[
            (both("w2", "B"), 2.5),
            (both("w2", "A"), -0.5),
            (vec![("part", one("w2"))], 0.5),
            (Vec::new(), 0.0),
        ],
    );
    let document = each.document(&identifier("q1"));
    assert!(document.contains("normal-maximum=\"2.5\""), "{document}");
}
