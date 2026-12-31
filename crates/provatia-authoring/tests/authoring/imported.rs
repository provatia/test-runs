//! Items written elsewhere, read as questions, or refused with what a
//! question would lose.

use std::collections::BTreeMap;

use provatia_authoring::questions::choices::{HowMany, PointsFor, ScoredOption};
use provatia_authoring::questions::help::{Help, SignedVideo, Translation};
use provatia_authoring::questions::look::OptionLabels;
use provatia_authoring::questions::one_answer::OneAnswer;
use provatia_authoring::questions::passage::Passage;
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::statements::{Statement, Statements};
use provatia_authoring::questions::typed::Accepted;
use provatia_authoring::questions::videos::{Captions, Video};
use provatia_authoring::questions::{Answers, Obstacle, Question};
use provatia_conformance::score_by;

use crate::scoring::several;
use crate::support::{answer_option, column, identifier, question, stated_question};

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

/// Who names the options of a question, and writes nothing, needs no more of
/// an item than its options.
#[test]
fn an_item_that_no_question_keeps_whole_is_read_for_its_options() {
    let options = choice("shuffle=\"true\" min-choices=\"1\"");
    let laid_out = format!("<div class=\"row\"><p>Look up.</p><div>{options}</div></div>");
    for shuffled in [&options, &laid_out].map(|body| imported("", body)) {
        assert!(Question::read(&shuffled).is_err());
        let (read, is_shuffled) = Question::read_only(&shuffled).expect("a question");
        assert!(is_shuffled);
        let Answers::OneAnswer(asked) = read.answers else {
            panic!("one right option")
        };
        assert_eq!(asked.right, identifier("B"));
        let named: Vec<_> = asked
            .options
            .iter()
            .map(|option| option.option.text.title())
            .collect();
        assert_eq!(named, [Some("Venus".to_owned()), Some("Mars".to_owned())]);
    }

    let (in_order, is_shuffled) =
        Question::read_only(&imported("", &choice(""))).expect("a question");
    assert!(!is_shuffled && in_order.asked.look.labels.is_none());
    let slider = "<qti-slider-interaction response-identifier=\"RESPONSE\" lower-bound=\"0\" upper-bound=\"9\"/>";
    assert_eq!(Question::read_only(&imported("", slider)), None);
}

#[test]
fn an_option_is_labelled_by_its_place() {
    let labels = |labels: OptionLabels| [0, 1, 25, 26].map(|place| labels.label(place));
    let some = |labels: [&str; 4]| labels.map(|label| Some(label.to_owned()));
    assert_eq!(labels(OptionLabels::None), [const { None }; 4]);
    assert_eq!(labels(OptionLabels::Numbers), some(["1", "2", "26", "27"]));
    let [a, b, z, _] = some(["a", "b", "z", ""]);
    assert_eq!(labels(OptionLabels::SmallLetters), [a, b, z, None]);
    let [a, b, z, _] = some(["A", "B", "Z", ""]);
    assert_eq!(labels(OptionLabels::CapitalLetters), [a, b, z, None]);
}

/// The document of a stimulus, with `language` among its attributes and
/// `direction` among those of its body.
fn stimulus(language: &str, direction: &str) -> String {
    format!(
        "<qti-assessment-stimulus xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" \
           identifier=\"mars\" title=\"Mars\"{language}>
           <qti-stimulus-body{direction}><p>Mars is red.</p></qti-stimulus-body>
         </qti-assessment-stimulus>"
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
/// platform/questions#Item that states what holds without it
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

/// platform/questions#Imported question with the same option twice
/// platform/questions#Imported option that only decorates
#[tokio::test]
async fn an_imported_question_whose_options_say_the_same_or_nothing_opens_and_can_be_mended() {
    let picture = |alt: &str| format!("<img src=\"venus.png\" alt=\"{alt}\"/>");
    let cases = [
        ("Mars".to_owned(), 1, "Venus".to_owned()),
        (picture(""), 0, picture("Venus")),
    ];
    for (option, at_fault, mended) in cases {
        let document = imported("", &choice("")).replace("Venus", &option);
        let question = Question::read(&document).expect("a question");
        let mut body = serde_json::to_value(&question).expect("JSON");
        let refused = stated_question(&body).await.expect_err("a refusal");
        let fields: Vec<_> = refused.iter().map(|error| error.field.as_str()).collect();
        assert_eq!(fields, [format!("/options/{at_fault}/text")]);
        body["options"][at_fault]["text"] = mended.into();
        stated_question(&body).await.expect("a question");
    }
}

/// platform/questions#Imported item without a language
#[test]
fn an_item_and_a_stimulus_without_a_language_are_read_without_one() {
    let document = imported("", &choice("")).replace(" xml:lang=\"en\"", "");
    let question = Question::read(&document).expect("a question");
    assert_eq!(question.common.language, None);
    let passage = Passage::read(&stimulus("", "")).expect("a passage");
    assert_eq!(passage.language, None);
}

/// platform/questions#Arabic item that states no direction
#[test]
fn a_body_need_not_state_the_direction_of_its_language() {
    let body = |document: String| {
        let (_, body) = document.split_once("-body").expect("a body");
        let (attributes, _) = body.split_once('>').expect("its attributes");
        attributes.to_owned()
    };
    let name = identifier("red");
    for (language, stated, again) in [
        ("ar", "", Some(" dir=\"rtl\"")),
        ("ar", " dir=\"auto\"", Some(" dir=\"rtl\"")),
        ("ar", " dir=\"ltr\"", None),
        ("en", " dir=\"ltr\"", Some("")),
        ("en", " dir=\"auto\"", Some("")),
        ("en", " dir=\"rtl\"", None),
    ] {
        let language = format!(" xml:lang=\"{language}\"");
        let item = imported("", &choice(""))
            .replace(" xml:lang=\"en\"", &language)
            .replace("<qti-item-body", &format!("<qti-item-body{stated}"));
        let question = Question::read(&item).ok();
        let written = question.map(|question| body(question.document(&name)));
        assert_eq!(written.as_deref(), again, "an item{language}{stated}");
        let passage = Passage::read(&stimulus(&language, stated)).ok();
        let written = passage.map(|passage| body(passage.document(&name)));
        assert_eq!(written.as_deref(), again, "a stimulus{language}{stated}");
    }
}

/// platform/questions#Item that states what holds without it
#[test]
fn a_column_that_any_number_of_statements_may_take_is_read_as_one_for_all() {
    let statements = ["Mars is red", "Venus is blue"].map(|text| Statement {
        statement: answer_option(&text[..1], text),
        right: vec![identifier("yes")],
    });
    let asked = question(
        Some(Points::ONE),
        Answers::Statements(Statements {
            statements: statements.to_vec(),
            columns: vec![column("yes", "Yes", None), column("no", "No", Some(1))],
            as_pairs: false,
            points_for: PointsFor::All,
            choose: HowMany::default(),
        }),
    );
    let document = asked.document(&identifier("q1"));
    let unbound = document.replace("match-max=\"2\"", "match-max=\"0\"");
    assert_ne!(unbound, document);
    assert_eq!(Question::read(&unbound), Ok(asked));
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
         <qti-map-entry map-key=\"A\" mapped-value=\"0\"/>\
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

/// An item written elsewhere accepts a text in one of the ways to type it, or
/// in several, and its key stands on a line of its own.
///
/// platform/questions#Imported answer that is typed
#[test]
fn an_imported_answer_is_read_without_the_ways_to_type_it() {
    let read = |entries: &str| {
        let document = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Book" xml:lang="id" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string">
    <qti-correct-response>
      <qti-value>
        Al-Qur’an
      </qti-value>
    </qti-correct-response>
    <qti-mapping>{entries}</qti-mapping>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body><p>Which? <qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>
</qti-assessment-item>"#
        );
        let question = Question::read(&document);
        question.map(|question| match question.answers {
            Answers::Typed(typed) => typed.accepted,
            answers => panic!("typed: {answers:?}"),
        })
    };
    let entry = |(key, points): (&str, &str)| {
        format!(r#"<qti-map-entry map-key="{key}" mapped-value="{points}"/>"#)
    };
    let one = Ok(Accepted::Text(vec!["Al-Qur’an".to_owned()]));
    for entries in [
        &[("Al-Qur’an", "1")][..],
        &[("Al-Qur’an", "1"), ("Al-Qur'an", "1")],
        &[(" Al-\u{ad}Qur’an ", "1.0"), ("al-qur'an", "1.0")],
        &[("Al-Qur’an", "1"), ("Al-Qur’an.", "1")],
    ] {
        assert_eq!(
            read(&entries.iter().copied().map(entry).collect::<String>()),
            one
        );
    }
    for entries in [
        &[("Al-Qur’an", "2"), ("Al-Qur'an", "1")][..],
        &[("Al-Qur’an", "2"), ("Al-Qur’an.", "1")],
        &[("\u{200b}", "1")],
    ] {
        let read = read(&entries.iter().copied().map(entry).collect::<String>());
        read.expect_err("something would be lost");
    }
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

/// platform/questions#Table with two right columns of a statement
#[test]
fn a_table_of_which_a_statement_has_two_right_columns_is_no_question() {
    let asked = question(
        Some(Points::ONE),
        Answers::Statements(Statements {
            statements: vec![Statement {
                statement: answer_option("S", "Saturn"),
                right: vec![identifier("rings"), identifier("giant")],
            }],
            columns: vec![
                column("rings", "Has rings", None),
                column("giant", "Is a giant", None),
            ],
            as_pairs: true,
            points_for: PointsFor::All,
            choose: HowMany::default(),
        }),
    );
    let document = asked.document(&identifier("q1"));
    let table = document.replace(
        "<qti-match-interaction ",
        "<qti-match-interaction class=\"qti-match-tabular\" ",
    );
    assert_ne!(table, document);
    let class = Obstacle::Attribute {
        element: "qti-match-interaction".to_owned(),
        name: "class".to_owned(),
    };
    assert_eq!(Question::read(&table), Err(vec![class]));
}

/// platform/questions#Slider item
/// platform/questions#Style sheet of an imported item
/// platform/questions#Picture of an imported item without its size
#[test]
fn what_a_question_would_lose_is_named() {
    let element = |name: &str| Obstacle::Element(name.to_owned());
    let attribute = |name: &str, element: &str| Obstacle::Attribute {
        element: element.to_owned(),
        name: name.to_owned(),
    };
    let missing = |part: &str| Obstacle::Missing(part.to_owned());
    let sheet = "<qti-stylesheet href=\"red.css\" type=\"text/css\"/>";
    let hotspots = "<qti-hotspot-interaction response-identifier=\"RESPONSE\"><qti-prompt>Where?</qti-prompt><img src=\"map.png\" alt=\"A map\"/>\
         <qti-hotspot-choice identifier=\"B\" shape=\"circle\" coords=\"9,9,9\"/></qti-hotspot-interaction>";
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
            imported(
                "",
                &format!(
                    "<video src=\"a.mp4\"><source src=\"a.webm\"/></video>{}",
                    choice("")
                ),
            ),
            vec![element("video")],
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
        (
            imported("", hotspots),
            vec![missing("width of img"), missing("height of img")],
        ),
        (
            imported(
                "",
                &format!(
                    "{}<p>Then:</p>{}",
                    choice(""),
                    choice("").replace("RESPONSE", "SECOND")
                ),
            )
            .replace(
                "<qti-outcome-declaration",
                "<qti-response-declaration identifier=\"SECOND\" cardinality=\"single\" \
                 base-type=\"identifier\"><qti-correct-response><qti-value>A</qti-value>\
                 </qti-correct-response></qti-response-declaration><qti-outcome-declaration",
            ),
            vec![element("p")],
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

/// Nobody can point at a place whose corners lie in one line.
#[test]
fn a_place_without_an_area_is_named() {
    let read = |corners: &str| {
        let hotspot = format!(
            "<qti-hotspot-interaction response-identifier=\"RESPONSE\"><qti-prompt>Where?</qti-prompt>\
             <img src=\"map.png\" alt=\"A map\" width=\"99\" height=\"99\"/>\
             <qti-hotspot-choice identifier=\"B\" shape=\"poly\" coords=\"{corners}\"/></qti-hotspot-interaction>"
        );
        Question::read(&imported("", &hotspot)).err()
    };
    let shape = Obstacle::Attribute {
        element: "qti-hotspot-choice".to_owned(),
        name: "shape".to_owned(),
    };
    assert_ne!(read("0,1,10,6,20,12"), Some(vec![shape.clone()]));
    assert_eq!(read("0,1,10,6,20,11"), Some(vec![shape]));
}
