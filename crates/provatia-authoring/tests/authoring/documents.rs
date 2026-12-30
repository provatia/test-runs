//! The documents of questions and passages: valid against the QTI 3.0.1
//! XSD, and read back as they were written.

use proptest::prelude::*;
use provatia_authoring::questions::bank::BankWord;
use provatia_authoring::questions::choices::{PointsFor, ScoredOption};
use provatia_authoring::questions::essay::Essay;
use provatia_authoring::questions::gaps::{BankGap, Filled, Gaps};
use provatia_authoring::questions::help::Help;
use provatia_authoring::questions::look::{Look, OptionLabels, Setting};
use provatia_authoring::questions::one_answer::OneAnswer;
use provatia_authoring::questions::passage::Passage;
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::sounds::Sound;
use provatia_authoring::questions::spoken::{Spoken, module_path};
use provatia_authoring::questions::texts::Text;
use provatia_authoring::questions::typed::{Accepted, Typed};
use provatia_authoring::questions::videos::Video;
use provatia_authoring::questions::{Answers, Obstacle, Question};
use provatia_qti::AssessmentItem;
use provatia_qti_runtime::ItemContent;
use provatia_service_testing::{validate_against_schema, validate_all_against_schema};
use serde_json::json;

use crate::any::{BLOCKS, HELPED, any_passage, any_question};
use crate::refused::{of_kind, options, request};
use crate::support::{answer_option, identifier, points, question, stated_question};

/// What the elements of a question may state and mean the same without: the
/// defaults of the XSD, and the name of the tool that wrote the item.
const SAYING_NOTHING: [&str; 25] = [
    "qti-assessment-item adaptive='false' tool-name='Pen' tool-version='2'",
    "qti-associable-hotspot match-min='0' show-hide='show'",
    "qti-card-entry default='false'",
    "qti-choice-interaction max-choices='1' min-choices='0' orientation='vertical' dir='auto' shuffle='false'",
    "qti-extended-text-interaction base='10' format='plain' min-strings='0'",
    "qti-feedback-block show-hide='show'",
    "qti-gap required='false' show-hide='show'",
    "qti-gap-img match-min='0' show-hide='show'",
    "qti-gap-match-interaction max-associations='1' shuffle='false'",
    "qti-gap-text match-min='0' show-hide='show'",
    "qti-graphic-gap-match-interaction max-associations='1'",
    "qti-hotspot-choice show-hide='show'",
    "qti-hotspot-interaction max-choices='1' min-choices='0'",
    "qti-hottext show-hide='show'",
    "qti-hottext-interaction max-choices='1' min-choices='0'",
    "qti-inline-choice fixed='false' show-hide='show'",
    "qti-inline-choice-interaction min-choices='0' required='false' shuffle='false'",
    "qti-map-entry case-sensitive='false'",
    "qti-mapping default-value='0'",
    "qti-match-interaction max-associations='1' min-associations='0' shuffle='false'",
    "qti-media-interaction loop='false' max-plays='0' min-plays='0'",
    "qti-outcome-declaration normal-minimum='0.0'",
    "qti-simple-associable-choice match-min='0'",
    "qti-simple-choice dir='auto' fixed='false' show-hide='show'",
    "qti-text-entry-interaction base='10'",
];

/// `document` with `attribute` on each element `element` that states none of
/// its name.
fn stating(document: &str, element: &str, attribute: &str) -> String {
    let name = attribute.split('=').next().expect("a name");
    let start = format!("<{element}");
    let mut parts = document.split(&start);
    let mut stated = parts.next().expect("a start").to_owned();
    for part in parts {
        stated.push_str(&start);
        let tag = part.split('<').next().expect("a tag");
        if tag.starts_with([' ', '/', '>']) && !tag.contains(&format!(" {name}=")) {
            stated.extend([" ", attribute]);
        }
        stated.push_str(part);
    }
    stated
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

    /// platform/questions#Item that states what holds without it
    #[test]
    fn what_says_nothing_in_an_item_makes_no_difference(question in any_question()) {
        let mut document = question.document(&identifier("q1"));
        for line in SAYING_NOTHING {
            let (element, attributes) = line.split_once(' ').expect("an element");
            for attribute in attributes.split(' ') {
                document = stating(&document, element, attribute);
            }
        }
        prop_assert_eq!(Question::read(&document), Ok(question), "{}", document);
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
        match Question::read(&added) {
            Ok(read) => {
                let written = read.document(&identifier("q1"));
                prop_assert!(written.contains("data-added=\"1\""), "{}", added);
            }
            Err(obstacles) => prop_assert!(!obstacles.is_empty(), "{}", added),
        }
    }

    /// An item that lacks an attribute is read as what it still says, or the
    /// refusal names something.
    #[test]
    fn nothing_left_out_of_an_item_is_missed_unnamed(
        question in any_question(),
        place in any::<prop::sample::Index>(),
    ) {
        let document = question.document(&identifier("q1"));
        let values: Vec<_> = document.match_indices("=\"").map(|(at, _)| at).collect();
        let value = values[place.index(values.len())];
        let start = document[..value].rfind(char::is_whitespace).expect("a name begins");
        let (_, after) = document[value + 2..].split_once('"').expect("a value ends");
        let without = format!("{}{after}", &document[..start]);
        if let Err(obstacles) = Question::read(&without) {
            prop_assert!(!obstacles.is_empty(), "{}", without);
        }
    }

    #[test]
    fn a_passage_is_read_as_it_was_written(passage in any_passage()) {
        let document = passage.document(&identifier("mars"));
        prop_assert_eq!(Passage::read(&document), Ok(passage));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1))]

    #[test]
    fn the_documents_of_questions_are_valid_and_their_items_run(
        questions in prop::collection::vec(any_question(), 256),
    ) {
        let document = |question: &Question| question.document(&identifier("q1"));
        let documents: Vec<String> = questions.iter().map(document).collect();
        validate_all_against_schema("imsqti_asiv3p0p1_v1p0.xsd", &documents);
        for document in documents {
            let item = AssessmentItem::read(&document).expect("the item is read");
            prop_assert!(ItemContent::new(item).is_ok(), "{}", document);
        }
    }
}

#[test]
fn the_document_of_a_passage_is_valid() {
    let passage = Passage {
        title: "The rivers of Mars".to_owned(),
        language: Some("ar".parse().expect("a language")),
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

#[test]
fn an_item_with_a_right_answer_of_too_many_digits_is_no_question() {
    let answers = Answers::Typed(Typed {
        accepted: Accepted::Number(vec!["999999999999999".parse().expect("a number")]),
        wrong_costs: Points::ZERO,
    });
    let document = question(Some(Points::ONE), answers).document(&identifier("q1"));
    let longer = document.replace("999999999999999", "9999999999999999");
    let lacks = Obstacle::Missing("a right answer of at most 15 digits".to_owned());
    assert_eq!(Question::read(&longer), Err(vec![lacks]), "{longer}");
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

#[tokio::test]
async fn the_words_of_a_prompt_need_no_paragraph() {
    let marked = json!({
        "text": "<p>Mark the verb.</p><p>Mars <span id=\"w1\">is</span> red.</p>",
        "right": ["w1"],
    });
    let question = stated_question(&of_kind("words", &marked)).await;
    let question = question.expect("a question");
    let document = question.document(&identifier("q1"));
    let without = document.replace("<p>Mark the verb.</p>", "Mark the verb.");
    assert_ne!(without, document);
    assert_eq!(Question::read(&without), Ok(question), "{without}");
}

/// A statement that may stand in two of three columns, and an option that
/// takes a point away beside others that give some.
#[tokio::test]
async fn what_a_candidate_can_reach_is_not_left_out_of_an_item() {
    let statement = json!({ "id": "S", "text": "Mars is red.", "right": ["O0"] });
    let another = json!({ "id": "T", "text": "Mars is blue.", "right": ["O1"] });
    let statements = json!({ "columns": options(3), "statements": [statement, another] });
    let scored = [("A", 0), ("B", 2), ("C", 1)]
        .map(|(id, points)| json!({ "id": id, "text": id, "points": points }));
    let cases = [
        (
            of_kind("statements", &statements),
            vec![("match-max=\"1\"", "match-max=\"2\"")],
            ("qti-simple-associable-choice", "match-max"),
        ),
        (
            request(&json!({ "options": scored })),
            vec![
                ("default-value=\"0\"", "default-value=\"-1\""),
                ("<qti-map-entry map-key=\"A\" mapped-value=\"0\"/>", ""),
            ],
            ("qti-mapping", "default-value"),
        ),
    ];
    for (body, changes, (element, name)) in cases {
        let question = stated_question(&body).await.expect("a question");
        let mut document = question.document(&identifier("q1"));
        for (stated, instead) in changes {
            assert!(document.contains(stated), "{document}");
            document = document.replace(stated, instead);
        }
        let lost = Obstacle::Attribute {
            element: element.to_owned(),
            name: name.to_owned(),
        };
        assert_eq!(Question::read(&document), Err(vec![lost]), "{document}");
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
            begin_early: false,
            playback: false,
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

/// platform/questions#Spoken question at the candidate's own pace
#[test]
fn a_spoken_question_states_what_it_lets_its_candidate_do_and_nothing_else() {
    for (begin_early, playback) in [(false, false), (true, false), (false, true)] {
        let spoken = question(
            Some(points("5")),
            Answers::Spoken(Spoken {
                prepare_seconds: 420,
                speak_seconds: 180,
                begin_early,
                playback,
                guide: None,
            }),
        );
        let document = spoken.document(&identifier("q1"));
        for (attribute, stated) in [
            ("data-begin-early", begin_early),
            ("data-playback", playback),
        ] {
            let written = document.contains(&format!("{attribute}=\"true\""));
            assert_eq!(written, stated, "{document}");
            assert_eq!(document.contains(attribute), stated, "{document}");
        }
        assert_eq!(Question::read(&document), Ok(spoken));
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
        begin_early: false,
        playback: false,
        guide: Some(guide),
    });
    for answers in [essay, spoken] {
        let document = question(Some(points("10")), answers).document(&identifier("q1"));
        assert!(document.contains("external-scored=\"human\""));
        let item = AssessmentItem::read(&document).expect("an item");
        let candidate = item.view(provatia_qti::View::Candidate).to_xml();
        assert!(!candidate.contains("iron oxide"), "{candidate}");
        let scorer = item.view(provatia_qti::View::Scorer).to_xml();
        assert!(scorer.contains("iron oxide"), "{scorer}");
    }
}
