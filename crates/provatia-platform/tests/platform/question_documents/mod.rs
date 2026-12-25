//! The documents of questions and passages: valid against the QTI 3.0.1
//! XSD, read back as they were written, and scored by the library as their
//! questions state; and items written elsewhere, read as questions.

mod any;
mod imported;
mod points_shown;
mod scoring;

use proptest::prelude::*;
use provatia_platform::content::questions::documents::bank::BankWord;
use provatia_platform::content::questions::documents::choices::{
    AnswerOption, PointsFor, ScoredOption,
};
use provatia_platform::content::questions::documents::essay::Essay;
use provatia_platform::content::questions::documents::gaps::{BankGap, Filled, Gaps};
use provatia_platform::content::questions::documents::help::Help;
use provatia_platform::content::questions::documents::look::{Look, OptionLabels, Setting};
use provatia_platform::content::questions::documents::one_answer::OneAnswer;
use provatia_platform::content::questions::documents::passage::Passage;
use provatia_platform::content::questions::documents::pictures::{Picture, Place, Shape};
use provatia_platform::content::questions::documents::points::Points;
use provatia_platform::content::questions::documents::sounds::Sound;
use provatia_platform::content::questions::documents::spoken::{Spoken, module_path};
use provatia_platform::content::questions::documents::statements::Column;
use provatia_platform::content::questions::documents::texts::Text;
use provatia_platform::content::questions::documents::typed::{Accepted, Typed};
use provatia_platform::content::questions::documents::videos::Video;
use provatia_platform::content::questions::documents::{Answers, Asked, Common, Question};
use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_runtime::ItemContent;
use provatia_service_testing::validate_against_schema;

use self::any::{BLOCKS, HELPED};
pub(crate) use self::any::{any_passage, any_question};

/// The identifier `text`.
pub(crate) fn identifier(text: &str) -> Identifier {
    text.parse().expect("an identifier")
}

/// The points `text`.
fn points(text: &str) -> Points {
    text.parse().expect("points")
}

/// The option `id` whose text is `text`.
fn answer_option(id: &str, text: &str) -> AnswerOption {
    AnswerOption {
        id: identifier(id),
        text: text.parse().expect("a line"),
    }
}

/// The column `id`, which takes `takes` statements.
fn column(id: &str, text: &str, takes: Option<u32>) -> Column {
    Column {
        column: answer_option(id, text),
        takes,
    }
}

/// The question "Which?" of `answers`, which gives `points`.
pub(crate) fn question(points: Option<Points>, answers: Answers) -> Question {
    Question {
        common: Common {
            title: "Which?".to_owned(),
            language: "en".parse().expect("a language"),
            passage: None,
            sounds: Vec::new(),
            videos: Vec::new(),
            help: Vec::new(),
            instructions: None,
            explanation: None,
            questions: None,
        },
        asked: Asked {
            text: "<p>Which?</p>".parse().expect("a text"),
            points,
            look: Look::default(),
        },
        answers,
    }
}

/// The identifiers `prefix` 1 to `prefix` 3.
fn three(prefix: &str) -> [Identifier; 3] {
    [1, 2, 3].map(|number| identifier(&format!("{prefix}{number}")))
}

/// The places "p1" to "p3", one of each shape.
fn three_places() -> Vec<Place> {
    let shapes = [
        Shape::Rectangle {
            left: 0,
            top: 0,
            width: 100,
            height: 50,
        },
        Shape::Circle {
            x: 200,
            y: 200,
            radius: 25,
        },
        Shape::Outline {
            corners: vec![[10, 100], [60, 100], [35, 150]],
        },
    ];
    let named = three("p").into_iter().zip(shapes);
    named
        .map(|(id, shape)| Place {
            name: format!("Place \"{id}\""),
            id,
            shape,
        })
        .collect()
}

/// A map of 640 by 480 pixels.
fn picture() -> Picture {
    Picture {
        file: "media/map.png".to_owned(),
        description: "A map".to_owned(),
        width: 640,
        height: 480,
    }
}

proptest! {
    /// platform/questions#Question read as it was written
    #[test]
    fn a_question_is_read_as_it_was_written(question in any_question()) {
        let document = question.document(&identifier("q1"));
        let read = Question::read(&document).map_err(|obstacles| {
            TestCaseError::fail(format!("{obstacles:?}\n{document}"))
        })?;
        prop_assert_eq!(&read, &question, "{}", document);
    }

    /// An attribute that no question knows, on any element of an item, is
    /// kept or keeps the item from being read.
    ///
    /// platform/questions#Style sheet of an imported item
    #[test]
    fn nothing_added_to_an_item_is_lost_unnamed(
        question in any_question(),
        place in any::<prop::sample::Index>(),
    ) {
        let document = question.document(&identifier("q1"));
        let ends: Vec<_> = document
            .match_indices('<')
            .filter(|(at, _)| document[at + 1..].starts_with(char::is_alphabetic))
            .map(|(at, _)| at + document[at..].find([' ', '/', '>']).expect("a tag ends"))
            .collect();
        let (before, after) = document.split_at(ends[place.index(ends.len())]);
        let added = format!("{before} data-added=\"1\"{after}");
        if let Ok(read) = Question::read(&added) {
            let written = read.document(&identifier("q1"));
            prop_assert!(written.contains("data-added=\"1\""), "{}", added);
        }
    }

    #[test]
    fn a_passage_is_read_as_it_was_written(passage in any_passage()) {
        let document = passage.document(&identifier("mars"));
        prop_assert_eq!(Passage::read(&document), Ok(passage));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn the_document_of_a_question_is_valid_and_its_item_runs(question in any_question()) {
        let document = question.document(&identifier("q1"));
        validate_against_schema("imsqti_asiv3p0p1_v1p0.xsd", &document);
        let item = AssessmentItem::read(&document).expect("the item is read");
        prop_assert!(ItemContent::new(item).is_ok(), "{}", document);
    }
}

#[test]
fn the_document_of_a_passage_is_valid() {
    let passage = Passage {
        title: "The rivers of Mars".to_owned(),
        language: "ar".parse().expect("a language"),
        text: [
            &BLOCKS.concat(),
            HELPED,
            "<audio src=\"mars.mp3\"/><video src=\"mars.mp4\"/>",
        ]
        .concat()
        .parse()
        .expect("a text"),
        sounds: vec![Sound {
            file: "mars.mp3".to_owned(),
            transcript: Some("<p>Water ran here.</p>".parse().expect("a text")),
            tests_listening: false,
        }],
        videos: vec![Video {
            file: "mars.mp4".to_owned(),
            captions: None,
            says_nothing: true,
        }],
        help: vec![Help {
            id: identifier("orbit"),
            explanation: Some("The path around a star".parse().expect("a text")),
            translations: Vec::new(),
            signed: None,
        }],
    };
    let document = passage.document(&identifier("mars"));
    validate_against_schema("imsqti_asiv3p0p1_v1p0.xsd", &document);
}

/// platform/questions#Words to put in gaps
#[test]
fn a_gap_filled_from_a_bank_stands_directly_in_each_block_that_holds_words() {
    for block in [
        "article", "aside", "div", "footer", "header", "nav", "p", "section",
    ] {
        let gaps = vec![BankGap {
            id: identifier("g1"),
            right: identifier("W1"),
        }];
        let bank = ["W1", "W2"].map(|id| BankWord {
            word: answer_option(id, "red"),
            uses: None,
        });
        let answers = Answers::Gaps(Gaps {
            filled: Filled::FromBank {
                gaps,
                bank: bank.to_vec(),
            },
            points_for: PointsFor::All,
        });
        let mut question = question(Some(Points::ONE), answers);
        let text = format!("<{block}>Mars is <span id=\"g1\"/>.</{block}>");
        question.asked.text = text.parse().expect("a text");
        let document = question.document(&identifier("q1"));
        assert_eq!(Question::read(&document), Ok(question), "{document}");
    }
}

/// The field of a typed answer may stand in a paragraph of its own.
#[test]
fn a_typed_question_that_ends_in_an_empty_paragraph_is_read_as_it_was_written() {
    let accepted = Accepted::Text(vec!["Mars".to_owned()]);
    let wrong_costs = Points::ZERO;
    let answers = Answers::Typed(Typed {
        accepted,
        wrong_costs,
    });
    let mut question = question(Some(Points::ONE), answers);
    for text in ["<p>Which?</p><p/>", "<p/>"] {
        question.asked.text = text.parse().expect("a text");
        let document = question.document(&identifier("q1"));
        assert_eq!(
            Question::read(&document).as_ref(),
            Ok(&question),
            "{document}"
        );
    }
}

/// platform/questions#Setting without a member
/// platform/questions#Options in two columns with letters
#[test]
fn the_look_is_read_by_its_members_and_a_setting_without_one_is_kept() {
    let options = ["A", "B"].map(|id| ScoredOption {
        option: answer_option(id, "Mars"),
        points: None,
    });
    let mut question = question(
        Some(Points::ONE),
        Answers::OneAnswer(OneAnswer {
            options: options.to_vec(),
            right: identifier("A"),
            wrong_costs: Points::ZERO,
        }),
    );
    question.asked.look = Look {
        labels: Some(OptionLabels::CapitalLetters),
        columns: Some(2),
        ..Look::default()
    };
    let document = question.document(&identifier("q1"));
    let written = "class=\"qti-labels-upper-alpha qti-choices-stacking-2\"";
    assert!(document.contains(written), "{document}");
    let imported = document.replace(
        written,
        "class=\"qti-choices-stacking-2 qti-choices-stacking-3 qti-input-control-hidden  \
         qti-labels-upper-alpha\" \
         data-clipboard=\"interaction\"",
    );
    let read = Question::read(&imported).expect("the item is a question");
    let kept: Vec<_> = read
        .asked
        .look
        .kept
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        kept,
        [
            "qti-choices-stacking-3",
            "qti-input-control-hidden",
            "data-clipboard=interaction"
        ]
    );
    assert_eq!(read.asked.look.columns, Some(2));
    assert_eq!(read.asked.look.labels, Some(OptionLabels::CapitalLetters));
    let foreign = document.replace(written, "class=\"red\"");
    let refused = Question::read(&foreign).expect_err("a class of a style sheet");
    assert_eq!(
        refused[0].to_string(),
        "class of qti-choice-interaction is nothing a question of the assessment platform states so"
    );
    for refused in [
        "red",
        "qti-",
        "qti-match-tabular",
        "data-x",
        "data-counter-unit=words",
        "onclick=x",
    ] {
        assert!(refused.parse::<Setting>().is_err(), "{refused}");
    }
}

/// platform/questions#Spoken question of another release
#[test]
fn a_spoken_question_is_read_whichever_release_wrote_its_module() {
    let spoken = question(
        Some(points("5")),
        Answers::Spoken(Spoken {
            prepare_seconds: 15,
            speak_seconds: 45,
            guide: None,
        }),
    );
    let document = spoken.document(&identifier("q1"));
    let path = module_path();
    let named = path.trim_end_matches(".js");
    assert!(document.contains(&format!("primary-path=\"{named}\"")));
    let naming = |module: &str| Question::read(&document.replace(named, module));

    let another = format!("modules/recording-{}", "0".repeat(32));
    for module in [named, &another, "modules/recording"] {
        assert_eq!(naming(module).as_ref(), Ok(&spoken), "{module}");
    }
    for module in ["modules/recording-2", "players/recorder"] {
        assert!(naming(module).is_err(), "{module}");
    }
}

/// platform/questions#Essay
#[test]
fn an_answer_that_a_marker_scores_states_its_range_and_hides_its_guide() {
    let guide: Text = "<p>Look for iron oxide.</p>".parse().expect("a text");
    let essay = Answers::Essay(Essay {
        least_words: Some(100),
        greatest_words: Some(250),
        guide: Some(guide.clone()),
    });
    let spoken = Answers::Spoken(Spoken {
        prepare_seconds: 15,
        speak_seconds: 45,
        guide: Some(guide),
    });
    for answers in [essay, spoken] {
        let document = question(Some(points("10")), answers).document(&identifier("q1"));
        assert!(
            document.contains("normal-maximum=\"10\" normal-minimum=\"0\" mastery-value")
                || document.contains("external-scored=\"human\"")
        );
        let item = AssessmentItem::read(&document).expect("an item");
        let candidate = item.view(provatia_qti::View::Candidate).to_xml();
        assert!(!candidate.contains("iron oxide"), "{candidate}");
        let scorer = item.view(provatia_qti::View::Scorer).to_xml();
        assert!(scorer.contains("iron oxide"), "{scorer}");
    }
}
