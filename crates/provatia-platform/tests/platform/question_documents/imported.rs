//! Items written elsewhere, read as questions, or refused with what a
//! question would lose.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use provatia_platform::content::questions::documents::choices::{PointsFor, ScoredOption};
use provatia_platform::content::questions::documents::help::{Help, SignedVideo, Translation};
use provatia_platform::content::questions::documents::one_answer::OneAnswer;
use provatia_platform::content::questions::documents::points::Points;
use provatia_platform::content::questions::documents::videos::{Captions, Video};
use provatia_platform::content::questions::documents::{Answers, Obstacle, Question};

use super::points_shown::fault_of_points;
use super::scoring::{score_by, several};
use super::{answer_option, identifier, question};

/// The document of a choice item written elsewhere, with `response` in
/// its body before the interaction and `before` among its parts.
fn imported(before: &str, interaction: &str) -> String {
    format!(
        "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" \
           time-dependent=\"false\" title=\"Red planet\" identifier=\"red\" xml:lang=\"en\">
           <qti-response-declaration base-type=\"identifier\" cardinality=\"single\" identifier=\"RESPONSE\">
             <qti-correct-response><qti-value>B</qti-value></qti-correct-response>
           </qti-response-declaration>
           <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\">
             <qti-default-value><qti-value>0.0</qti-value></qti-default-value>
           </qti-outcome-declaration>
           {before}
           <qti-item-body>{interaction}</qti-item-body>
           <qti-response-processing
             template=\"https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml\"/>
         </qti-assessment-item>"
    )
}

/// A choice between Venus and Mars, with `attributes`.
fn choice(attributes: &str) -> String {
    format!(
        "<qti-choice-interaction response-identifier=\"RESPONSE\" {attributes}>
           <qti-prompt>Which planet is <em>red</em>?</qti-prompt>
           <qti-simple-choice identifier=\"A\" fixed=\"false\">Venus</qti-simple-choice>
           <qti-simple-choice identifier=\"B\">
             Mars
           </qti-simple-choice>
         </qti-choice-interaction>"
    )
}

/// The question whether Venus or Mars is right, which Mars is.
fn one_of_two() -> Question {
    question(
        Some(Points::ONE),
        Answers::OneAnswer(OneAnswer {
            options: vec![
                ScoredOption {
                    option: answer_option("A", "Venus"),
                    points: None,
                },
                ScoredOption {
                    option: answer_option("B", "Mars"),
                    points: None,
                },
            ],
            right: identifier("B"),
            wrong_costs: Points::ZERO,
        }),
    )
}

/// platform/questions#Imported choice item
/// platform/questions#Item in another hand
#[test]
fn a_choice_item_written_elsewhere_is_read_as_a_question() {
    let document = imported("", &choice("shuffle=\"false\""));
    let mut expected = one_of_two();
    expected.common.title = "Red planet".to_owned();
    expected.asked.text = "Which planet is <em>red</em>?".parse().expect("a text");
    let by_another_url = document.replace("match_correct.xml", "match_correct");
    for document in [document, by_another_url] {
        assert_eq!(Question::read(&document).as_ref(), Ok(&expected));
    }
}

/// platform/questions#Imported question scored so
#[test]
fn an_imported_question_whose_wrong_options_take_nothing_away_is_read_so_and_kept() {
    let document = imported("", &choice("max-choices=\"2\"").replace(
        "</qti-choice-interaction>",
        "<qti-simple-choice identifier=\"C\">The red one</qti-simple-choice></qti-choice-interaction>",
    ))
    .replace("cardinality=\"single\" identifier", "cardinality=\"multiple\" identifier")
    .replace(
        "</qti-correct-response>",
        "<qti-value>C</qti-value></qti-correct-response><qti-mapping default-value=\"0\">\
         <qti-map-entry map-key=\"B\" mapped-value=\"1\"/>\
         <qti-map-entry map-key=\"C\" mapped-value=\"1\"/></qti-mapping>",
    )
    .replace("match_correct", "map_response");
    let question = Question::read(&document).expect("a question");
    let Answers::SeveralAnswers(answers) = &question.answers else {
        panic!("{question:?} is of another kind");
    };
    assert_eq!(answers.points_for, PointsFor::EachRight);
    assert_eq!(answers.choose.greatest, Some(2));
    let saved = question.document(&identifier("red"));
    for (chosen, expected) in [(["B", "C"], 2.0), (["A", "C"], 1.0)] {
        for document in [&document, &saved] {
            let responses = BTreeMap::from([(identifier("RESPONSE"), several(&chosen))]);
            let score = score_by(document, responses).expect("the response is taken");
            assert!(
                (score - expected).abs() < f64::EPSILON,
                "{chosen:?}: {score}"
            );
        }
    }

    let of_any_number = document.replace("max-choices=\"2\"", "max-choices=\"0\"");
    assert!(Question::read(&of_any_number).is_err());
}

/// What the documents say of a word and of a video where the player looks
/// for it, by the names QTI gives the supports. The examination that offers
/// them to a candidate is of the tests of the operations and of the player.
#[test]
fn help_and_captions_stand_where_a_player_looks_for_them() {
    let mut asked = one_of_two();
    let directions =
        "<p><span data-catalog-idref=\"directions\">Choose the right answer.</span></p>";
    let played = "<video src=\"orbit.mp4\"/>";
    asked.asked.text = format!("{played}{directions}").parse().expect("a text");
    asked.common.help = vec![Help {
        id: identifier("directions"),
        explanation: Some("Choose <b>one</b>".parse().expect("a text")),
        translations: vec![Translation {
            language: "id".parse().expect("a language"),
            text: "Pilih jawaban yang benar.".parse().expect("a text"),
        }],
        signed: Some(SignedVideo {
            language: "ase".parse().expect("a language"),
            file: "signed.mp4".to_owned(),
        }),
    }];
    asked.common.videos = vec![Video {
        file: "orbit.mp4".to_owned(),
        captions: Some(Captions {
            file: "orbit.vtt".to_owned(),
            language: "id".parse().expect("a language"),
        }),
        says_nothing: false,
    }];
    let document = asked.document(&identifier("q1"));
    let words: Vec<&str> = document.split_whitespace().collect();
    let document = words.join(" ").replace("> <", "><");
    for expected in [
        "<video src=\"orbit.mp4\"><track kind=\"captions\" src=\"orbit.vtt\" srclang=\"id\"/></video>",
        "<qti-catalog id=\"directions\"><qti-card support=\"glossary-on-screen\"><qti-html-content>Choose <b>one</b></qti-html-content></qti-card>",
        "<qti-card support=\"keyword-translation\"><qti-card-entry xml:lang=\"id\"><qti-html-content>Pilih jawaban yang benar.</qti-html-content></qti-card-entry></qti-card>",
        "<qti-card support=\"sign-language\"><qti-card-entry xml:lang=\"ase\"><qti-file-href mime-type=\"video/mp4\">signed.mp4</qti-file-href></qti-card-entry></qti-card>",
    ] {
        assert!(document.contains(expected), "{expected}\n{document}");
    }
    let (start, cards) = document
        .split_once("<qti-card support=\"glossary-on-screen\">")
        .expect("the explanation");
    let (explanation, others) = cards.split_once("</qti-card>").expect("the card ends");
    let (others, end) = others
        .split_once("</qti-catalog>")
        .expect("the catalog ends");
    let reordered = format!(
        "{start}{others}<qti-card support=\"glossary-on-screen\">{explanation}</qti-card></qti-catalog>{end}"
    );
    for document in [&document, &reordered] {
        assert_eq!(Question::read(document).as_ref(), Ok(&asked), "{document}");
    }
    let unused = document.replace(" data-catalog-idref=\"directions\"", "");
    let refused = Question::read(&unused).expect_err("no word has the help");
    assert_eq!(refused, [Obstacle::Element("qti-catalog-info".to_owned())]);
}

/// platform/questions#Slider item
/// platform/questions#Style sheet of an imported item
#[test]
fn what_a_question_would_lose_is_named() {
    let element = |name: &str| Obstacle::Element(name.to_owned());
    let attribute = |name: &str, element: &str| Obstacle::Attribute {
        element: element.to_owned(),
        name: name.to_owned(),
    };
    let missing = |part: &str| Obstacle::Missing(part.to_owned());
    let sheet = "<qti-stylesheet href=\"red.css\" type=\"text/css\"/>";
    let slider = "<qti-slider-interaction response-identifier=\"RESPONSE\" lower-bound=\"0\" upper-bound=\"9\"/>";
    let cases = [
        (
            imported(sheet, &choice("")),
            vec![element("qti-stylesheet")],
        ),
        (
            imported(sheet, slider)
                .replace("base-type=\"identifier\"", "base-type=\"integer\"")
                .replace("<qti-value>B<", "<qti-value>2<"),
            vec![element("qti-slider-interaction"), element("qti-stylesheet")],
        ),
        (
            imported("", &choice("shuffle=\"true\" min-choices=\"1\"")),
            vec![
                attribute("shuffle", "qti-choice-interaction"),
                attribute("min-choices", "qti-choice-interaction"),
            ],
        ),
        (
            imported("", &format!("{}<p>Look again.</p>", choice(""))),
            vec![element("p")],
        ),
        (
            imported("", &choice("")).replace(" xml:lang=\"en\"", ""),
            vec![missing("xml:lang of qti-assessment-item")],
        ),
        (
            imported(
                "<qti-outcome-declaration identifier=\"BONUS\" cardinality=\"single\" base-type=\"float\"/>",
                &choice(""),
            ),
            vec![element("qti-outcome-declaration BONUS")],
        ),
        (
            // The item is scored by its rule alone (`qti/item-processing`),
            // which no question states beside a template.
            imported("", &choice("")).replace(
                "match_correct.xml\"/>",
                "match_correct.xml\"><qti-set-outcome-value identifier=\"SCORE\">\
                 <qti-base-value base-type=\"float\">2</qti-base-value>\
                 </qti-set-outcome-value></qti-response-processing>",
            ),
            vec![element("qti-set-outcome-value")],
        ),
        (
            imported("", "<p>Nothing to answer.</p>"),
            vec![missing("an interaction")],
        ),
    ];
    for (document, expected) in cases {
        assert_eq!(Question::read(&document), Err(expected), "{document}");
    }
    let refused = Question::read("<qti-assessment-item/>").expect_err("no item");
    assert!(
        matches!(refused.as_slice(), [Obstacle::Unreadable(_)]),
        "{refused:?}"
    );
}

/// The path and document of each item of the reference simulations.
fn reference_items() -> Vec<(String, String)> {
    let programmes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes");
    let mut items = Vec::new();
    for programme in fs::read_dir(programmes).expect("the simulations are listed") {
        let directory = programme.expect("an entry").path().join("package/items");
        let Ok(files) = fs::read_dir(directory) else {
            continue;
        };
        for file in files {
            let path = file.expect("a file").path();
            if path.extension().is_some_and(|extension| extension == "xml") {
                let document = fs::read_to_string(&path).expect("the item is read");
                items.push((path.display().to_string(), document));
            }
        }
    }
    items.sort();
    items
}

/// What of the items of the reference simulations no question holds. An item
/// that is not read has one of them, and each keeps one from being read.
const OBSTACLES: [&str; 32] = [
    "an interaction is missing, which a question of the assessment platform states",
    "aria-label of qti-text-entry-interaction is nothing a question of the assessment platform states so",
    "data-questions of qti-assessment-item is nothing a question of the assessment platform states so",
    "external-scored of qti-outcome-declaration is missing, which a question of the assessment platform states",
    "identifier of qti-variable is nothing a question of the assessment platform states so",
    "normal-minimum of qti-outcome-declaration is missing, which a question of the assessment platform states",
    "placeholder-text of qti-text-entry-interaction is nothing a question of the assessment platform states so",
    "qti-and is nothing a question of the assessment platform holds there",
    "qti-base-value is nothing a question of the assessment platform holds there",
    "qti-correct-response is missing, which a question of the assessment platform states",
    "qti-correct-response is nothing a question of the assessment platform holds there",
    "qti-match is missing, which a question of the assessment platform states",
    "qti-order-interaction is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration CONTENT is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration DEVELOPMENT is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration FORM is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration GRAMMAR is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration LINGUISTIC_RANGE is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration ORAL_FLUENCY is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration PRONUNCIATION is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration SCORE is missing, which a question of the assessment platform states",
    "qti-outcome-declaration SPELLING is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration VOCABULARY is nothing a question of the assessment platform holds there",
    "qti-outcome-declaration VOCABULARY_RANGE is nothing a question of the assessment platform holds there",
    "qti-response-condition is missing, which a question of the assessment platform states",
    "qti-response-condition is nothing a question of the assessment platform holds there",
    "qti-response-else is nothing a question of the assessment platform holds there",
    "qti-set-outcome-value is nothing a question of the assessment platform holds there",
    "qti-sum is missing, which a question of the assessment platform states",
    "the item holds the weight IRT_A, measured for it as candidates were given it, which a change of it would make false",
    "the item holds the weight IRT_B, measured for it as candidates were given it, which a change of it would make false",
    "the right column of a statement in qti-correct-response is missing, which a question of the assessment platform states",
];

#[test]
fn the_items_of_the_reference_simulations_are_read_as_scored_unless_a_named_part_would_be_lost() {
    let mut reasons = BTreeMap::<Vec<String>, usize>::new();
    let mut read = BTreeMap::<String, [usize; 2]>::new();
    for (path, document) in &reference_items() {
        let programme = path.rsplit('/').nth(3).unwrap_or_default();
        let [read, all] = read.entry(programme.to_owned()).or_default();
        *all += 1;
        match Question::read(document) {
            Ok(question) => {
                assert_eq!(fault_of_points(&question, document), None, "{path}");
                *read += 1;
            }
            Err(obstacles) => {
                let named = obstacles.iter().map(ToString::to_string).collect();
                *reasons.entry(named).or_default() += 1;
            }
        }
    }
    println!("items read of all, by programme: {read:?}");
    for (named, count) in &reasons {
        println!("{count}: {named:?}");
    }
    let named: BTreeSet<_> = reasons.keys().flatten().map(String::as_str).collect();
    assert_eq!(named, BTreeSet::from(OBSTACLES));
}
