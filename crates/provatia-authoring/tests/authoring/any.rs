//! Questions and passages drawn at random, of every kind and setting.

use proptest::option;
use proptest::prelude::*;
use proptest::sample::{select, subsequence};
use provatia_authoring::questions::bank::BankWord;
use provatia_authoring::questions::choices::{AnswerOption, HowMany, PointsFor, ScoredOption};
use provatia_authoring::questions::essay::Essay;
use provatia_authoring::questions::gaps::{BankGap, Filled, Gaps, ListGap, TypedGap};
use provatia_authoring::questions::help::{Help, SignedVideo, Translation};
use provatia_authoring::questions::labels::{LabelledPlace, Labels};
use provatia_authoring::questions::look::{Look, OptionLabels, Side};
use provatia_authoring::questions::one_answer::OneAnswer;
use provatia_authoring::questions::parts::{Part, Parts};
use provatia_authoring::questions::passage::{Passage, PassageReference};
use provatia_authoring::questions::places::Places;
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::several_answers::SeveralAnswers;
use provatia_authoring::questions::sounds::{PlayedSound, Sound};
use provatia_authoring::questions::spoken::Spoken;
use provatia_authoring::questions::statements::{Column, Statement, Statements};
use provatia_authoring::questions::texts::Text;
use provatia_authoring::questions::typed::{Accepted, Typed};
use provatia_authoring::questions::videos::{Captions, Video};
use provatia_authoring::questions::words::Words;
use provatia_authoring::questions::{Answers, Asked, Common, Question};
use provatia_qti::{Identifier, Language};

use crate::support::{answer_option, identifier, picture, points, three, three_places};

/// The blocks that the texts of drawn questions are made of.
pub(crate) const BLOCKS: [&str; 8] = [
    "<p>Which planet is <strong>red</strong> &amp; <em>cold</em>?</p>",
    "<p>Is H<sub>2</sub>O &lt; 10 m<sup>2</sup>?</p>",
    "<ul><li>Mars</li><li><p>Venus</p></li></ul>",
    "<table><tbody><tr><th scope=\"row\">Mars</th><td>4</td></tr></tbody></table>",
    "<p>Solve <math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mfrac><mi>x</mi><mn>2</mn></mfrac></math>.</p>",
    "<p><img src=\"mars.png\" alt=\"\" width=\"200\"/></p>",
    "<p xml:lang=\"ja\"><ruby>漢<rt>かん</rt></ruby>字 です。</p>",
    "<blockquote class=\"qti-bordered\"><p>Mars</p></blockquote>",
];

/// The lines that the options of drawn questions are.
const LINES: [&str; 5] = [
    "Mars",
    "x &lt; <em>2</em>",
    "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><msup><mi>x</mi><mn>2</mn></msup></math>",
    "<img src=\"mars.png\" alt=\"Mars\"/>",
    "المريخ",
];

fn any_points() -> impl Strategy<Value = Points> {
    select(vec!["0", "1", "0.25", "2.5", "1000"]).prop_map(points)
}

/// A text of one block or more, with none loose at its end.
fn any_blocks() -> impl Strategy<Value = Text> {
    subsequence(BLOCKS.to_vec(), 1..4).prop_map(|blocks| blocks.concat().parse().expect("a text"))
}

/// A language, or the lack of one that an imported item may have.
fn any_language() -> impl Strategy<Value = Option<Language>> {
    let tags = select(vec![Some("en"), Some("ar"), Some("ja"), None]);
    tags.prop_map(|tag| tag.map(|tag| tag.parse().expect("a language")))
}

/// Options `prefix` 1, 2, and so on, as many as `count` says, no two alike.
fn any_options(
    prefix: &'static str,
    count: std::ops::Range<usize>,
) -> impl Strategy<Value = Vec<AnswerOption>> {
    let lines = Just(LINES.to_vec()).prop_shuffle();
    (lines, count).prop_map(move |(lines, count)| {
        let numbered = lines.iter().take(count).enumerate();
        numbered
            .map(|(index, line)| answer_option(&format!("{prefix}{}", index + 1), line))
            .collect()
    })
}

fn any_points_for() -> impl Strategy<Value = PointsFor> {
    select(vec![PointsFor::All, PointsFor::Each])
}

/// The same of a question of which a wrong answer may take points away.
fn any_points_for_several() -> impl Strategy<Value = PointsFor> {
    select(PointsFor::ALL.to_vec())
}

fn any_one_answer() -> impl Strategy<Value = (Option<Points>, Answers)> {
    let own = any::<bool>();
    let parts = (any_options("O", 2..6), any::<prop::sample::Index>(), own);
    let scored = (any_points(), any_points(), any_points());
    (parts, scored).prop_map(|((options, right, own), (points, other, cost))| {
        let right = options[right.index(options.len())].id.clone();
        let (most, least) = (points.max(other), points.min(other));
        let options = options.into_iter().map(|option| ScoredOption {
            points: own.then(|| if option.id == right { most } else { least }),
            option,
        });
        let answers = OneAnswer {
            options: options.collect(),
            right,
            wrong_costs: if own { Points::ZERO } else { cost },
        };
        ((!own).then_some(points), Answers::OneAnswer(answers))
    })
}

fn any_how_many() -> impl Strategy<Value = HowMany> {
    let text = option::of(Just("Pilih \"2\"".to_owned()));
    let number = || option::of(1u32..4);
    (number(), number(), text).prop_map(|(least, greatest, text)| HowMany {
        least,
        greatest: greatest.map(|greatest| greatest.max(least.unwrap_or(1))),
        text: text.filter(|_| least.or(greatest).is_some()),
    })
}

fn any_several_answers() -> impl Strategy<Value = (Option<Points>, Answers)> {
    any_options("O", 2..6)
        .prop_flat_map(|options| {
            let right: Vec<_> = options.iter().map(|option| option.id.clone()).collect();
            let count = right.len();
            (Just(options), subsequence(right, 1..=count))
        })
        .prop_flat_map(|parts| {
            let scored = (any_points_for_several(), any_points());
            (Just(parts), scored, any_how_many())
        })
        .prop_map(|((options, right), (points_for, points), choose)| {
            let answers = SeveralAnswers {
                points_for,
                choose: letting(&choose, points_for, &right, options.len()),
                options,
                right,
            };
            (Some(points), Answers::SeveralAnswers(answers))
        })
}

fn any_statements() -> impl Strategy<Value = (Option<Points>, Answers)> {
    let rights =
        prop::collection::vec(prop::collection::vec(any::<prop::sample::Index>(), 1..3), 5);
    (
        (any_options("S", 1..5), any_options("C", 2..4), rights),
        (any_points_for(), any_points(), any_how_many()),
        (any::<bool>(), option::of(6u32..9)),
    )
        .prop_map(
            |((statements, columns, rights), (points_for, points, choose), (as_pairs, takes))| {
                let statements: Vec<_> = statements
                    .into_iter()
                    .zip(rights)
                    .map(|(statement, chosen)| {
                        let mut right: Vec<_> = chosen
                            .iter()
                            .map(|right| columns[right.index(columns.len())].id.clone())
                            .collect();
                        right.sort();
                        right.dedup();
                        right.truncate(if as_pairs { 2 } else { 1 });
                        Statement { statement, right }
                    })
                    .collect();
                let right: Vec<_> = statements
                    .iter()
                    .flat_map(|statement| statement.right.clone())
                    .collect();
                let has_several = right.len() > statements.len();
                let most = statements.len() * if has_several { columns.len() } else { 1 };
                let columns = columns
                    .into_iter()
                    .map(|column| Column { column, takes })
                    .collect();
                let answers = Statements {
                    statements,
                    columns,
                    as_pairs,
                    points_for,
                    choose: letting(&choose, points_for, &right, most),
                };
                (Some(points), Answers::Statements(answers))
            },
        )
}

fn any_accepted() -> impl Strategy<Value = Accepted> {
    let whole = subsequence(vec!["42", "-7", "0"], 1..3);
    let numbers = subsequence(vec!["3.5", "-0.05", "0.5", "10", "100.01"], 1..4);
    let accepted = prop_oneof![whole, numbers]
        .prop_map(|numbers| {
            let numbers = numbers.iter().map(|text| text.parse().expect("a number"));
            Accepted::Number(numbers.collect())
        })
        .boxed();
    let texts = subsequence(vec!["Olympus Mons", "a \"b\" & <c>", "火星", "3.5"], 1..4)
        .prop_map(|texts| Accepted::Text(texts.into_iter().map(ToOwned::to_owned).collect()));
    accepted.prop_union(texts.boxed())
}

fn any_typed() -> impl Strategy<Value = (Option<Points>, Answers)> {
    (any_accepted(), any_points(), any_points()).prop_map(|(accepted, points, wrong_costs)| {
        let answers = Typed {
            accepted,
            wrong_costs,
        };
        (Some(points), Answers::Typed(answers))
    })
}

/// `choose`, letting a candidate choose all that is `right`, and `most` at
/// most, or no more than those where `points_for` takes nothing away for a
/// wrong one, and asking for no more than those.
fn letting(choose: &HowMany, points_for: PointsFor, right: &[Identifier], most: usize) -> HowMany {
    let most = most.try_into().expect("a count");
    let right = right.len().try_into().expect("a count");
    HowMany {
        least: choose.least.map(|least: u32| least.min(right)),
        greatest: match points_for {
            PointsFor::EachRight => Some(right),
            _ => choose.greatest.map(|greatest| greatest.clamp(right, most)),
        },
        text: choose.text.clone(),
    }
}

fn any_bank() -> impl Strategy<Value = Vec<BankWord>> {
    let uses = option::of(1u32..4);
    (any_options("W", 3..6), uses).prop_map(|(words, uses)| {
        let words = words.into_iter();
        words.map(|word| BankWord { word, uses }).collect()
    })
}

fn any_filled() -> impl Strategy<Value = Filled> {
    let from_list = any_options("C", 2..5).prop_map(|choices| Filled::FromList {
        gaps: three("g")
            .map(|id| ListGap {
                id,
                choices: choices.clone(),
                right: identifier("C2"),
            })
            .to_vec(),
    });
    let from_bank = any_bank().prop_map(|bank| Filled::FromBank {
        gaps: three("g")
            .into_iter()
            .zip(three("W"))
            .map(|(id, right)| BankGap { id, right })
            .collect(),
        bank,
    });
    let typed = (any_accepted(), option::of(1u32..40), any::<bool>()).prop_map(
        |(accepted, width, dashes)| Filled::Typed {
            gaps: three("g")
                .map(|id| TypedGap {
                    id,
                    accepted: accepted.clone(),
                    width,
                })
                .to_vec(),
            dashes: dashes && width.is_some_and(|width| width <= 20),
        },
    );
    prop_oneof![from_list, from_bank, typed]
}

fn any_gaps() -> impl Strategy<Value = (Option<Points>, Answers)> {
    (any_filled().boxed(), any_points_for(), any_points()).prop_map(
        |(filled, points_for, points)| (Some(points), Answers::Gaps(Gaps { filled, points_for })),
    )
}

fn any_words() -> impl Strategy<Value = (Option<Points>, Answers)> {
    let right = subsequence(three("w").to_vec(), 1..=3);
    (
        right,
        any_points_for_several(),
        any_points(),
        any_how_many(),
    )
        .prop_map(|(right, points_for, points, choose)| {
            let answers = Words {
                points_for,
                choose: letting(&choose, points_for, &right, 3),
                right,
            };
            (Some(points), Answers::Words(answers))
        })
}

fn any_places() -> impl Strategy<Value = (Option<Points>, Answers)> {
    let right = subsequence(three("p").to_vec(), 1..=3);
    (
        right,
        any_points_for_several(),
        any_points(),
        any_how_many(),
    )
        .prop_map(|(right, points_for, points, choose)| {
            let answers = Places {
                picture: picture(),
                places: three_places(),
                points_for,
                choose: letting(&choose, points_for, &right, 3),
                right,
            };
            (Some(points), Answers::Places(answers))
        })
}

fn any_labels() -> impl Strategy<Value = (Option<Points>, Answers)> {
    (any_bank(), any_points_for(), any_points()).prop_map(|(bank, points_for, points)| {
        let places = three_places().into_iter().zip(three("W"));
        let answers = Labels {
            picture: picture(),
            places: places
                .map(|(place, right)| LabelledPlace { place, right })
                .collect(),
            bank,
            points_for,
        };
        (Some(points), Answers::Labels(answers))
    })
}

/// The kinds of question that no marker scores.
fn any_scored() -> impl Strategy<Value = (Option<Points>, Answers)> {
    prop_oneof![
        any_one_answer().boxed(),
        any_several_answers().boxed(),
        any_statements().boxed(),
        any_typed().boxed(),
        any_gaps().boxed(),
        any_words().boxed(),
        any_places().boxed(),
        any_labels().boxed(),
    ]
}

/// The text of a question with `answers`: `text`, with the gaps or the
/// words that the kind takes from it.
fn text_for(answers: &Answers, text: &Text) -> Text {
    let marks = match answers {
        Answers::Gaps(_) => {
            "<p>It <span id=\"g1\"/> here<sup><span id=\"g2\"/></sup>.</p>\
             <ul><li><span id=\"g3\"/></li></ul>"
        }
        Answers::Words(_) => {
            "<p><span id=\"w1\">It</span> is <em><span id=\"w2\">very <b>hot</b></span></em>.</p>\
             <p><span id=\"w3\">There</span></p>"
        }
        _ => "",
    };
    format!("{text}{marks}").parse().expect("a text")
}

/// The look `drawn` as far as the answers of the kind of `answers` can have
/// it.
fn look_for(answers: &Answers, drawn: &Look) -> Look {
    let in_text = matches!(
        answers,
        Answers::Parts(_)
            | Answers::Gaps(Gaps {
                filled: Filled::FromList { .. } | Filled::Typed { .. },
                ..
            })
    );
    if in_text {
        return Look::default();
    }
    Look {
        width: drawn.width.filter(|_| matches!(answers, Answers::Typed(_))),
        lines: drawn.lines.filter(|_| matches!(answers, Answers::Essay(_))),
        ..drawn.clone()
    }
}

fn any_look() -> impl Strategy<Value = Look> {
    let labels = prop_oneof![
        Just(OptionLabels::None),
        Just(OptionLabels::Numbers),
        Just(OptionLabels::SmallLetters),
        Just(OptionLabels::CapitalLetters),
    ];
    let side = prop_oneof![
        Just(Side::Top),
        Just(Side::Bottom),
        Just(Side::Left),
        Just(Side::Right),
    ];
    let kept = ["qti-input-control-hidden", "data-clipboard=interaction"]
        .map(|setting| setting.parse().expect("a setting"));
    (
        option::of(labels),
        option::of(1u32..=5),
        option::of(side),
        (option::of(1u32..60), option::of(1u32..20)),
        subsequence(kept.to_vec(), 0..=2),
    )
        .prop_map(|(labels, columns, words_side, (width, lines), kept)| Look {
            labels,
            columns,
            words_side,
            width,
            lines,
            kept,
        })
}

fn any_parts() -> impl Strategy<Value = (Option<Points>, Answers)> {
    let part = (
        any_scored().boxed(),
        any_blocks(),
        any::<bool>(),
        any_look(),
    );
    (prop::collection::vec(part, 2..4), option::of(any_points())).prop_map(|(parts, whole)| {
        let numbered = parts.into_iter().enumerate();
        let mut has_marks = false;
        let parts = numbered.filter_map(|(index, ((points, mut answers), text, loose, look))| {
            // A mark is named once in a question.
            if matches!(answers, Answers::Gaps(_) | Answers::Words(_)) {
                if has_marks {
                    return None;
                }
                has_marks = true;
            }
            if whole.is_some() {
                // What a part gives by itself is nothing the question states.
                match &mut answers {
                    Answers::OneAnswer(answers) => {
                        answers.wrong_costs = Points::ZERO;
                        for option in &mut answers.options {
                            option.points = None;
                        }
                    }
                    Answers::Typed(answers) => answers.wrong_costs = Points::ZERO,
                    Answers::SeveralAnswers(SeveralAnswers { points_for, .. })
                    | Answers::Statements(Statements { points_for, .. })
                    | Answers::Gaps(Gaps { points_for, .. })
                    | Answers::Words(Words { points_for, .. })
                    | Answers::Places(Places { points_for, .. })
                    | Answers::Labels(Labels { points_for, .. }) => *points_for = PointsFor::All,
                    Answers::Essay(_) | Answers::Spoken(_) | Answers::Parts(_) => {}
                }
            }
            let is_choice = matches!(answers, Answers::OneAnswer(_));
            let text = if loose && is_choice {
                "Which?".parse().expect("a text")
            } else {
                text_for(&answers, &text)
            };
            Some(Part {
                id: identifier(&format!("part{index}")),
                asked: Asked {
                    text,
                    points: points.filter(|_| whole.is_none()),
                    look: look_for(&answers, &look),
                },
                answers,
            })
        });
        let mut parts: Vec<_> = parts.collect();
        if let [part] = parts.as_slice() {
            // Two parts whose marks have one name were drawn.
            let mut other = part.clone();
            other.id = identifier("other");
            other.asked.look = Look::default();
            other.asked.text = "<p>How many?</p>".parse().expect("a text");
            other.answers = Answers::Typed(Typed {
                accepted: Accepted::Number(vec!["2".parse().expect("a number")]),
                wrong_costs: Points::ZERO,
            });
            parts.push(other);
        }
        (whole, Answers::Parts(Parts { parts }))
    })
}

fn any_marked() -> impl Strategy<Value = (Option<Points>, Answers)> {
    let guide = option::of(any_blocks());
    let words = option::of(1u32..500);
    (any_points(), guide, words, any::<bool>(), any::<bool>()).prop_map(
        |(points, guide, words, is_essay, is_free)| {
            let answers = if is_essay {
                Answers::Essay(Essay {
                    least_words: words,
                    greatest_words: words.map(|words| words * 2),
                    guide,
                })
            } else {
                Answers::Spoken(Spoken {
                    prepare_seconds: 0,
                    speak_seconds: 45,
                    begin_early: is_free,
                    playback: is_free,
                    guide,
                })
            };
            (Some(points), answers)
        },
    )
}

fn any_sound() -> impl Strategy<Value = Sound> {
    option::of(option::of(any_blocks())).prop_map(|stands| Sound {
        file: "media/mars.mp3".to_owned(),
        tests_listening: stands == Some(None),
        transcript: stands.flatten(),
    })
}

/// A video, where something stands for what is said in it, and the block that
/// plays it.
fn any_video() -> impl Strategy<Value = (Option<Video>, String)> {
    option::of(option::of(select(vec!["id", "en-GB"]))).prop_map(|stands| {
        let file = "media/orbit.mp4";
        let video = stands.map(|language| Video {
            file: file.to_owned(),
            captions: language.map(|language| Captions {
                file: "media/orbit.vtt".to_owned(),
                language: language.parse().expect("a language"),
            }),
            says_nothing: language.is_none(),
        });
        let block = format!("<video src=\"{file}\" width=\"320\" height=\"180\"/>");
        (video, block)
    })
}

/// Help with the word that [`HELPED`] holds.
fn any_help() -> impl Strategy<Value = Help> {
    let translations = subsequence(vec!["id", "ja", "zh-Hans"], 0..=3);
    (
        option::of(any_blocks()),
        translations,
        select(vec![None, Some("ase"), Some("bsl")]),
    )
        .prop_filter(
            "help says something",
            |(explanation, translations, signed)| {
                explanation.is_some() || !translations.is_empty() || signed.is_some()
            },
        )
        .prop_map(|(explanation, translations, signed)| Help {
            id: identifier("orbit"),
            explanation,
            translations: translations
                .into_iter()
                .map(|language| Translation {
                    language: language.parse().expect("a language"),
                    text: "<b>orbit</b>".parse().expect("a text"),
                })
                .collect(),
            signed: signed.map(|language| SignedVideo {
                language: language.parse().expect("a language"),
                file: "media/orbit signed.mp4".to_owned(),
            }),
        })
}

/// A block with a word that has help.
pub(crate) const HELPED: &str =
    "<p>An <span class=\"qti-underline\" data-catalog-idref=\"orbit\">orbit</span> is what?</p>";

pub(crate) fn any_question() -> impl Strategy<Value = Question> {
    let answers = prop_oneof![
        6 => any_scored().boxed(),
        1 => any_marked().boxed(),
        2 => any_parts().boxed(),
    ];
    let sound = (any_sound(), option::of(1u8..=10), any::<[bool; 2]>());
    let sound =
        sound.prop_map(
            |(sound, plays, [starts_by_itself, repeats_by_itself])| PlayedSound {
                sound,
                plays,
                starts_by_itself,
                repeats_by_itself,
            },
        );
    let loose = option::of(select(LINES.to_vec()));
    (
        (answers, any_blocks(), loose, option::of(any_blocks())),
        (option::of(sound), any::<[bool; 2]>()),
        (
            option::of(any_video()),
            option::of(any_help()),
            any::<bool>(),
        ),
        (any_look(), option::of(any_blocks())),
        (any_language(), option::of(1u32..=999)),
    )
        .prop_map(
            |(
                ((points, mut answers), text, loose, explanation),
                (sound, [has_passage, in_part]),
                (video, help, explained),
                (look, instructions),
                (language, questions),
            )| {
                let audio = if sound.is_some() {
                    "<audio src=\"media/mars.mp3\" controls=\"controls\"/>"
                } else {
                    ""
                };
                let audio = match &mut answers {
                    Answers::Parts(parts) if in_part => {
                        let text = &mut parts.parts[0].asked.text;
                        *text = format!("{audio}<p>Hear it.</p>{text}")
                            .parse()
                            .expect("a text");
                        ""
                    }
                    _ => audio,
                };
                let in_text = matches!(
                    answers,
                    Answers::Typed(_) | Answers::Gaps(_) | Answers::Words(_) | Answers::Parts(_)
                );
                // What stands in the text stands in a block of it.
                let loose = loose.filter(|_| !in_text);
                let (video, played) = video.unwrap_or_default();
                let helped = if help.is_some() { HELPED } else { "" };
                let media = format!("{played}{helped}");
                // The texts of a question share its videos and its help.
                let (media, explanation) = match explanation {
                    Some(explanation) if explained => {
                        let explanation = format!("{explanation}{media}");
                        (String::new(), Some(explanation.parse().expect("a text")))
                    }
                    explanation => (media, explanation),
                };
                let text = format!("{audio}{media}{text}{}", loose.unwrap_or_default());
                let text = text_for(&answers, &text.parse().expect("a text"));
                Question {
                    common: Common {
                        title: "Red & \"hot\" <planet>".to_owned(),
                        language,
                        passage: has_passage.then(|| PassageReference {
                            identifier: identifier("mars"),
                            href: "mars.xml".to_owned(),
                        }),
                        sounds: sound.into_iter().collect(),
                        videos: video.into_iter().collect(),
                        help: help.into_iter().collect(),
                        instructions,
                        explanation,
                        questions,
                    },
                    asked: Asked {
                        text,
                        points,
                        look: look_for(&answers, &look),
                    },
                    answers,
                }
            },
        )
}

pub(crate) fn any_passage() -> impl Strategy<Value = Passage> {
    let parts = (
        any_language(),
        any_blocks(),
        any_sound(),
        any_video(),
        any_help(),
    );
    parts.prop_map(|(language, text, sound, (video, played), help)| {
        let text =
            format!("<audio src=\"media/mars.mp3\" autoplay=\"autoplay\"/>{played}{HELPED}{text}");
        Passage {
            title: "The rivers of Mars".to_owned(),
            language,
            text: text.parse().expect("a text"),
            sounds: Some(sound)
                .filter(Sound::is_described)
                .into_iter()
                .collect(),
            videos: video.into_iter().collect(),
            help: vec![help],
        }
    })
}
