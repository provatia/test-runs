//! The keys that no candidate can give, and the items that score nobody.

use std::time::{Duration, Instant};

use provatia_qti::{AssessmentItem, Identifier, UnmatchedKey};

use crate::support;

/// The body of a question whose options are `A` and `B`.
const TWO_CHOICES: &str = r#"<qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">Phobos</qti-simple-choice><qti-simple-choice identifier="B">Deimos</qti-simple-choice></qti-choice-interaction>"#;

/// The item that declares `RESPONSE` as `declared` with the key `key`, holds
/// `body`, and is scored by the standard template `template`.
fn item(declared: &str, key: &str, body: &str, template: &str) -> AssessmentItem {
    AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" {declared}>{key}</qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>{body}</qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/{template}.xml"/>
</qti-assessment-item>"#
    ))
    .unwrap_or_else(|error| panic!("{declared} {key}: {error}"))
}

/// A correct response of `values`, separated by commas.
fn correct(values: &str) -> String {
    let values = values.replace(", ", "</qti-value><qti-value>");
    format!("<qti-correct-response><qti-value>{values}</qti-value></qti-correct-response>")
}

/// An element `element` of each of `identifiers`, with further `attributes`
/// and `content`.
fn each(element: &str, identifiers: [&str; 3], attributes: &str, content: &str) -> String {
    identifiers
        .map(|identifier| {
            format!(r#"<{element} identifier="{identifier}"{attributes}>{content}</{element}>"#)
        })
        .concat()
}

/// Each of `keys` as `variable: values beside options at line:column`, with
/// how many values an answer holds at most where they are more.
fn written(keys: &[UnmatchedKey]) -> Vec<String> {
    keys.iter()
        .map(|key| {
            let values: Vec<&str> = key.values.iter().map(String::as_str).collect();
            let options: Vec<&str> = key.options.iter().map(Identifier::as_str).collect();
            let position = key.location.position().expect("the document was read");
            let most = key.most.map(|most| format!(", {most} at most"));
            format!(
                "{}: {} beside {} at {position}{}",
                key.variable,
                values.join(", "),
                options.join(", "),
                most.unwrap_or_default()
            )
        })
        .collect()
}

/// qti/content-inspection#Correct response beside the options
/// qti/content-inspection#Only key beside the options
/// qti/content-inspection#Pair with an end that is gone
/// qti/content-inspection#Pair the wrong way round
#[test]
fn a_correct_response_that_an_interaction_does_not_offer_is_reported_and_scores_nobody() {
    const IMAGE: &str = r#"<img src="orbits.svg" alt="Orbits" width="400" height="200"/>"#;
    let hotspots = |element: &str, more: &str| {
        ["H1", "H2"]
            .map(|identifier| {
                format!(
                    r#"<{element} identifier="{identifier}" shape="circle" coords="9,9,9"{more}/>"#
                )
            })
            .concat()
    };
    let choices = |element: &str, more: &str| {
        ["A", "B"]
            .map(|identifier| {
                format!(r#"<{element} identifier="{identifier}"{more}>x</{element}>"#)
            })
            .concat()
    };
    let used_once = r#" match-max="1""#;
    let single = r#"cardinality="single" base-type="identifier""#;
    let ordered = r#"cardinality="ordered" base-type="identifier""#;
    let pairs = r#"cardinality="multiple" base-type="pair""#;
    let directed = r#"cardinality="multiple" base-type="directedPair""#;
    let row = choices("qti-simple-associable-choice", used_once);
    // The interaction, the type of its variable, its content, a key it
    // offers, one it does not, and its options.
    let cases = [
        ("choice", single, choices("qti-simple-choice", ""), "B", "C", "A, B"),
        ("order", ordered, choices("qti-simple-choice", ""), "B, A", "B, C", "A, B"),
        ("associate", pairs, row.clone(), "B A", "A C", "A, B"),
        (
            "match",
            directed,
            format!(
                "<qti-simple-match-set>{row}</qti-simple-match-set><qti-simple-match-set>{}</qti-simple-match-set>",
                row.replace(r#""A""#, r#""X""#).replace(r#""B""#, r#""Y""#)
            ),
            "A Y",
            "C Y",
            "A, B, X, Y",
        ),
        (
            "gap-match",
            directed,
            r#"<qti-gap-text identifier="T1" match-max="1">Mars</qti-gap-text><p><qti-gap identifier="G1"/> <qti-gap identifier="G2"/></p>"#.to_owned(),
            "T1 G2",
            "T1 G3",
            "T1, G1, G2",
        ),
        ("inline-choice", single, choices("qti-inline-choice", ""), "A", "C", "A, B"),
        ("hottext", single, format!("<p>{}</p>", choices("qti-hottext", "")), "A", "C", "A, B"),
        ("hotspot", single, format!("{IMAGE}{}", hotspots("qti-hotspot-choice", "")), "H2", "H3", "H1, H2"),
        ("graphic-order", ordered, format!("{IMAGE}{}", hotspots("qti-hotspot-choice", "")), "H2, H1", "H2, H3", "H1, H2"),
        ("graphic-associate", pairs, format!("{IMAGE}{}", hotspots("qti-associable-hotspot", used_once)), "H1 H2", "H1 H3", "H1, H2"),
        (
            "graphic-gap-match",
            directed,
            format!(
                r#"{IMAGE}<qti-gap-img identifier="T1" match-max="1">{IMAGE}</qti-gap-img>{}"#,
                hotspots("qti-associable-hotspot", used_once)
            ),
            "T1 H1",
            "T2 H1",
            "T1, H1, H2",
        ),
    ];
    for (interaction, declared, content, offered, missing, options) in cases {
        let element = format!("qti-{interaction}-interaction");
        let body = format!(r#"<{element} response-identifier="RESPONSE">{content}</{element}>"#);
        let body = if interaction == "inline-choice" {
            format!("<p>{body}</p>")
        } else {
            body
        };
        let sound = item(declared, &correct(offered), &body, "match_correct");
        assert_eq!(
            written(&sound.unmatched_keys()),
            Vec::<String>::new(),
            "{interaction}"
        );
        assert!(!sound.scores_nobody(), "{interaction}");
        let mut faulty = vec![missing.to_owned()];
        if declared == directed {
            let (source, target) = offered.split_once(' ').expect("the key is a pair");
            faulty.extend([
                format!("{target} {source}"),
                format!("{source} {source}"),
                format!("{target} {target}"),
            ]);
        }
        for key in faulty {
            let faulty = item(declared, &correct(&key), &body, "match_correct");
            let wrong = key.rsplit(", ").next().unwrap_or_default();
            assert_eq!(
                written(&faulty.unmatched_keys()),
                [format!("RESPONSE: {wrong} beside {options} at 2:3")],
                "{interaction}"
            );
            assert!(faulty.scores_nobody(), "{interaction} {key}");
        }
    }
}

/// qti/content-inspection#Three correct options of which two may be chosen
/// qti/content-inspection#Three correct options, each worth a point
#[test]
fn a_key_of_more_answers_than_a_candidate_can_give_is_reported() {
    const IMAGE: &str = r#"<img src="orbits.svg" alt="Orbits" width="400" height="200"/>"#;
    const ABC: [&str; 3] = ["A", "B", "C"];
    const XYZ: [&str; 3] = ["X", "Y", "Z"];
    let twice = r#" match-max="2""#;
    let choices = each("qti-simple-choice", ABC, "", "x");
    let row = |identifiers| each("qti-simple-associable-choice", identifiers, twice, "x");
    let spots = |element, identifiers, more: &str| {
        let attributes = format!(r#" shape="circle" coords="9,9,9"{more}"#);
        each(element, identifiers, &attributes, "")
    };
    let hotspots = format!("{IMAGE}{}", spots("qti-hotspot-choice", ABC, ""));
    // The interaction, the type of its variable, and its content.
    let cases = [
        ("choice", "identifier", choices.clone()),
        ("hotspot", "identifier", hotspots.clone()),
        (
            "hottext",
            "identifier",
            format!("<p>{}</p>", each("qti-hottext", ABC, "", "x")),
        ),
        ("order", "identifier", choices),
        ("graphic-order", "identifier", hotspots),
        ("associate", "pair", row(ABC)),
        (
            "graphic-associate",
            "pair",
            format!("{IMAGE}{}", spots("qti-associable-hotspot", ABC, twice)),
        ),
        (
            "match",
            "directedPair",
            [ABC, XYZ]
                .map(|set| format!("<qti-simple-match-set>{}</qti-simple-match-set>", row(set)))
                .concat(),
        ),
        (
            "gap-match",
            "directedPair",
            format!(
                "{}<p>{}</p>",
                each("qti-gap-text", ABC, twice, "x"),
                each("qti-gap", XYZ, "", "")
            ),
        ),
        (
            "graphic-gap-match",
            "directedPair",
            format!(
                "{IMAGE}{}{}",
                each("qti-gap-img", ABC, twice, IMAGE),
                spots("qti-associable-hotspot", XYZ, twice)
            ),
        ),
    ];
    let reported = |item: &AssessmentItem| {
        let keys = item.unmatched_keys();
        let keys: Vec<_> = keys
            .iter()
            .map(|key| (key.values.len(), key.most))
            .collect();
        (keys, item.scores_nobody())
    };
    for (interaction, base_type, content) in cases {
        let (cardinality, least) = if interaction.ends_with("order") {
            ("ordered", r#" min-choices="1""#)
        } else {
            ("multiple", "")
        };
        let (limit, key) = match base_type {
            "identifier" => ("max-choices", "A, B, C"),
            "pair" => ("max-associations", "A B, B C, C A"),
            _ => ("max-associations", "A X, B Y, C Z"),
        };
        let declared = format!(r#"cardinality="{cardinality}" base-type="{base_type}""#);
        let limited_to = |most: u64| {
            let element = format!("qti-{interaction}-interaction");
            let body = format!(
                r#"<{element} response-identifier="RESPONSE" {limit}="{most}"{least}>{content}</{element}>"#
            );
            item(&declared, &correct(key), &body, "match_correct")
        };
        let two = reported(&limited_to(2));
        assert_eq!(two, (vec![(0, Some(2))], true), "{interaction}");
        assert_eq!(reported(&limited_to(3)), (vec![], false), "{interaction}");
    }

    let chosen = |most: u64, key: &str, template: &str| {
        let body = format!(
            r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="{most}">{}</qti-choice-interaction>"#,
            each("qti-simple-choice", ABC, "", "x")
        );
        let declared = r#"cardinality="multiple" base-type="identifier""#;
        reported(&item(declared, key, &body, template))
    };
    let unlimited = chosen(0, &correct("A, B, C"), "match_correct");
    assert_eq!(unlimited, (vec![], false), "no limit");
    let entries = ABC.map(|key| format!(r#"<qti-map-entry map-key="{key}" mapped-value="1"/>"#));
    let mapped = correct("A, B, C") + "<qti-mapping>" + &entries.concat() + "</qti-mapping>";
    let mapped = chosen(2, &mapped, "map_response");
    assert_eq!(mapped, (vec![(0, Some(2))], false), "a point for each");
}

/// qti/content-inspection#Gap match that states no maximum
#[test]
fn a_key_of_several_pairs_is_reported_where_no_maximum_is_stated() {
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair">{}</qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body><qti-gap-match-interaction response-identifier="RESPONSE">{}</qti-gap-match-interaction></qti-item-body>
  <qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value></qti-response-processing>
</qti-assessment-item>"#,
        correct("A X, B Y"),
        r#"<qti-gap-text identifier="A" match-max="1">a</qti-gap-text><qti-gap-text identifier="B" match-max="1">b</qti-gap-text><p><qti-gap identifier="X"/> <qti-gap identifier="Y"/></p>"#
    ))
    .expect("the item reads");
    let [key] = &item.unmatched_keys()[..] else {
        panic!("the key is reported");
    };
    assert_eq!((key.values.len(), key.most), (0, Some(1)));
    assert!(!item.scores_nobody());
}

/// Interactions whose options keep to a match group or a `match-max`: in the
/// match interaction `A` goes with `Y` alone, and elsewhere an option is in
/// one pair or in two.
const CONSTRAINED: [(&str, &str); 5] = [
    (
        "match",
        r#"<qti-simple-match-set><qti-simple-associable-choice identifier="A" match-max="2" match-group="Y"/><qti-simple-associable-choice identifier="B" match-max="2"/></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="X" match-max="2"/><qti-simple-associable-choice identifier="Y" match-max="2" match-group="A"/></qti-simple-match-set>"#,
    ),
    (
        "associate",
        r#"<qti-simple-associable-choice identifier="A" match-max="2"/><qti-simple-associable-choice identifier="B" match-max="1"/><qti-simple-associable-choice identifier="C" match-max="2"/>"#,
    ),
    (
        "gap-match",
        r#"<qti-gap-text identifier="A" match-max="1">a</qti-gap-text><qti-gap-text identifier="B" match-max="2">b</qti-gap-text><p><qti-gap identifier="X"/><qti-gap identifier="Y"/></p>"#,
    ),
    (
        "graphic-gap-match",
        r#"<img src="orbits.svg" alt="Orbits"/><qti-gap-text identifier="A" match-max="1">a</qti-gap-text><qti-gap-text identifier="B" match-max="2">b</qti-gap-text><qti-associable-hotspot identifier="X" shape="circle" coords="9,9,9" match-max="2"/><qti-associable-hotspot identifier="Y" shape="circle" coords="9,9,9" match-max="2"/>"#,
    ),
    (
        "choice",
        r#"<qti-simple-choice identifier="A"/><qti-simple-choice identifier="B"/>"#,
    ),
];

/// One of [`CONSTRAINED`], a key that a candidate can give, one that no
/// candidate can, the value of it that is wrong, and how many of its values
/// an answer holds where each is right by itself.
type Keys = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    Option<u64>,
);

const KEYS: [Keys; 10] = [
    ("match", "A Y", "A X", Some("A X"), None),
    ("match", "B X", "B Y", Some("B Y"), None),
    ("match", "A Y, B X", "B X, B X", None, Some(1)),
    ("associate", "A B, C A", "A A, C B", Some("A A"), None),
    ("associate", "A C, A B", "B A, B C", None, Some(1)),
    ("associate", "A C", "A C, C A", None, Some(1)),
    ("gap-match", "B X, B Y", "A X, A Y", None, Some(1)),
    ("gap-match", "A X, B Y", "A X, B X", None, Some(1)),
    (
        "graphic-gap-match",
        "B X, B X, A Y",
        "B X, B X, A X",
        None,
        Some(2),
    ),
    ("choice", "A, B", "A, A", None, Some(1)),
];

/// The test of interpretation INT-030 of the conformance suite.
/// qti/content-inspection#Pair outside a match group
/// qti/content-inspection#Choice paired with itself
/// qti/content-inspection#Option used more often than its match-max
#[test]
fn a_key_keeps_the_match_group_and_the_match_max_of_each_option() {
    for (interaction, given, key, wrong, most) in KEYS {
        let content = CONSTRAINED.iter().find(|(name, _)| *name == interaction);
        let (_, content) = content.expect("the interaction is among them");
        let (base_type, limit) = match interaction {
            "choice" => ("identifier", "max-choices"),
            "associate" => ("pair", "max-associations"),
            _ => ("directedPair", "max-associations"),
        };
        let declared = format!(r#"cardinality="multiple" base-type="{base_type}""#);
        let body = format!(
            r#"<qti-{interaction}-interaction response-identifier="RESPONSE" {limit}="0">{content}</qti-{interaction}-interaction>"#
        );
        let sound = item(&declared, &correct(given), &body, "match_correct");
        assert_eq!(sound.unmatched_keys(), [], "{interaction} {given}");
        assert!(!sound.scores_nobody(), "{interaction} {given}");
        let faulty = item(&declared, &correct(key), &body, "match_correct");
        let [reported] = &faulty.unmatched_keys()[..] else {
            panic!("{interaction} {key}: one key is reported");
        };
        assert!(
            reported.values.iter().map(String::as_str).eq(wrong),
            "{interaction} {key}: {:?}",
            reported.values
        );
        assert_eq!(reported.most, most, "{interaction} {key}");
        assert!(faulty.scores_nobody(), "{interaction} {key}");
    }
}

/// Of about as many options and values as a document may hold: to look for
/// each value among all options takes far longer.
#[test]
fn a_large_key_is_inspected_in_time_that_grows_with_its_size() {
    let each = |prefix: &str, count: u32, element: &str, more: &str| -> String {
        let option = |index| format!(r#"<{element} identifier="{prefix}{index}"{more}/>"#);
        (0..count).map(option).collect()
    };
    let associable = |prefix| {
        let more = r#" match-max="1""#;
        let choices = each(prefix, 14_000, "qti-simple-associable-choice", more);
        format!("<qti-simple-match-set>{choices}</qti-simple-match-set>")
    };
    let choices = each("A", 30_000, "qti-simple-choice", "");
    let questions = [
        (
            r#"cardinality="multiple" base-type="identifier""#,
            (0..30_000).map(|index| format!("A{index}")).collect(),
            format!(
                r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="0">{choices}</qti-choice-interaction>"#
            ),
        ),
        (
            r#"cardinality="multiple" base-type="directedPair""#,
            (0..14_000)
                .map(|index| format!("A{index} X{index}"))
                .collect::<Vec<_>>(),
            format!(
                r#"<qti-match-interaction response-identifier="RESPONSE" max-associations="0">{}{}</qti-match-interaction>"#,
                associable("A"),
                associable("X")
            ),
        ),
    ];
    for (declared, key, body) in questions {
        let item = item(declared, &correct(&key.join(", ")), &body, "match_correct");
        let began = Instant::now();
        assert_eq!(item.unmatched_keys(), []);
        let taken = began.elapsed();
        assert!(taken < Duration::from_secs(5), "{declared}: {taken:?}");
    }
}

/// qti/content-inspection#Key that template processing sets
#[test]
fn a_correct_response_that_template_processing_sets_is_not_reported() {
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">{}</qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-processing><qti-set-correct-response identifier="RESPONSE"><qti-base-value base-type="identifier">A</qti-base-value></qti-set-correct-response></qti-template-processing>
  <qti-item-body>{TWO_CHOICES}</qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#,
        correct("C")
    ))
    .expect("the item reads");
    assert_eq!(written(&item.unmatched_keys()), Vec::<String>::new());
    assert!(!item.scores_nobody());
}

/// qti/content-inspection#Entry that takes points away
/// qti/content-inspection#One entry of several beside the options
/// qti/content-inspection#Upper bound of 0
#[test]
fn a_mapping_scores_nobody_when_nothing_a_candidate_can_give_is_worth_points() {
    let entries = |attributes: &str, entries: &[(&str, &str)]| {
        let entries = entries
            .iter()
            .map(|(key, value)| {
                format!(r#"<qti-map-entry map-key="{key}" mapped-value="{value}"/>"#)
            })
            .collect::<Vec<_>>()
            .concat();
        format!("<qti-mapping{attributes}>{entries}</qti-mapping>")
    };
    let reported = "RESPONSE: E beside A, B at 2:3";
    // The key, what is reported of it, and whether it scores nobody, where any
    // number of options may be chosen and where one is.
    let cases = [
        (
            entries("", &[("A", "1"), ("B", "1"), ("E", "-1")]),
            None,
            [false, false],
        ),
        (
            entries("", &[("A", "1"), ("E", "1")]),
            Some(reported),
            [false, false],
        ),
        (entries("", &[("E", "1")]), Some(reported), [true, true]),
        (
            entries(r#" default-value="0.5""#, &[("E", "1")]),
            Some(reported),
            [false, false],
        ),
        // Bounds hold for the whole of several values.
        (
            entries(r#" lower-bound="1""#, &[("E", "1")]),
            Some(reported),
            [false, true],
        ),
        (
            entries(r#" upper-bound="0""#, &[("A", "1")]),
            None,
            [true, false],
        ),
        (entries("", &[("A", "0"), ("B", "-1")]), None, [true, true]),
        // One of two options that are both mapped is not worth the default.
        (
            entries(r#" default-value="1""#, &[("A", "0"), ("B", "-1")]),
            None,
            [false, true],
        ),
    ];
    let any_number = TWO_CHOICES.replacen(' ', r#" max-choices="0" "#, 1);
    let bodies = [("multiple", &any_number[..]), ("single", TWO_CHOICES)];
    for (key, expected, scores_nobody) in cases {
        let expected: Vec<&str> = expected.into_iter().collect();
        for ((cardinality, body), scores_nobody) in bodies.into_iter().zip(scores_nobody) {
            let declared = format!(r#"cardinality="{cardinality}" base-type="identifier""#);
            let item = item(&declared, &key, body, "map_response");
            assert_eq!(written(&item.unmatched_keys()), expected, "{key}");
            assert_eq!(item.scores_nobody(), scores_nobody, "{cardinality} {key}");
        }
    }

    let key = correct("A, E") + &entries("", &[("A", "1"), ("E", "1"), ("F", "1")]);
    let declared = r#"cardinality="multiple" base-type="identifier""#;
    let item = item(declared, &key, TWO_CHOICES, "map_response");
    assert_eq!(
        written(&item.unmatched_keys()),
        ["RESPONSE: E, F beside A, B at 2:3, 1 at most"]
    );
    assert!(!item.scores_nobody());
}

/// qti/content-inspection#Right answer that shows nothing
#[test]
fn a_typed_answer_scores_nobody_when_its_key_shows_nothing() {
    let entry = |key: &str| {
        format!(r#"<qti-mapping><qti-map-entry map-key="{key}" mapped-value="1"/></qti-mapping>"#)
    };
    // The template, the key, and whether it scores nobody.
    let cases = [
        ("match_correct", correct(" York\n"), false),
        ("match_correct", correct(" \n&#x200B;"), true),
        ("match_correct", correct(""), true),
        ("map_response", entry("York"), false),
        ("map_response", entry(" &#xAD;"), true),
    ];
    for (template, key, scores_nobody) in cases {
        let typed = item(
            r#"cardinality="single" base-type="string""#,
            &key,
            r#"<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#,
            template,
        );
        assert_eq!(written(&typed.unmatched_keys()), Vec::<String>::new());
        assert_eq!(typed.scores_nobody(), scores_nobody, "{template} {key:?}");
    }
}

/// A fault told of a sound item would send its author to look for nothing. Of
/// the examples of 1EdTech, nine have a gap match interaction that states no
/// `max-associations`, which is then 1, and a correct response of two or three
/// pairs. In one of them, the key runs from the hotspot `C1` to the image
/// `squirrel`, where a pair runs from an image to a hotspot.
#[test]
fn of_the_examples_and_the_items_here_only_keys_that_nobody_can_give_are_reported() {
    const EXAMPLES: &str = "conformance/sources/qti-examples/qtiv3-examples/";
    let mut reported = Vec::new();
    for directory in [
        "conformance/sources/qti-examples",
        "conformance/fixtures",
        "content",
    ] {
        for path in support::documents_under(directory) {
            let Ok(item) = AssessmentItem::read(&support::document(&path)) else {
                continue;
            };
            for key in written(&item.unmatched_keys()) {
                reported.push(format!("{path}: {key}"));
            }
            if item.scores_nobody() {
                reported.push(format!("{path}: scores nobody"));
            }
        }
    }
    let expected = [
        "items/shared-vocabulary/Items/Item_QTI3_Gap_Match_01/gap-match-qti3.xml: RESPONSE:  beside W, Sp, Su, A, G1, G2 at 3:3, 1 at most",
        "items/shared-vocabulary/Items/Item_QTI3_Gap_Match_02/gap-match-qti3.xml: RESPONSE1:  beside W, Sp, Su, A, G1, G2 at 3:3, 1 at most",
        "items/shared-vocabulary/Items/Item_QTI3_Gap_Match_03/gap-match-qti3.xml: RESPONSE1:  beside W, Sp, Su, A, G1, G2 at 3:3, 1 at most",
        "packaging/BBQsTest/id-f8e13982226c/jumble-gapMatch.xml: RESPONSE4:  beside F, C, S, H, G1, G2, G3 at 18:5, 1 at most",
        "packaging/items/gap_match.xml: RESPONSE:  beside W, Sp, Su, A, G1, G2 at 5:2, 1 at most",
        "packaging/items/graphic_gap_match.xml: RESPONSE:  beside CBG, EBG, EDI, GLA, MAN, MCH, A, B, C at 5:2, 1 at most",
        "packaging/items/graphic_gap_match_text.xml: RESPONSE:  beside CBG, EBG, EDI, GLA, MAN, MCH, A, B, C at 5:3, 1 at most",
        "packaging/items/media_coords.xml: RESPONSE: C1 squirrel beside squirrel, C1 at 5:3, 1 at most",
        "packaging/items/media_coords.xml: scores nobody",
        "packaging/items/multi-input.xml: RESPONSE4:  beside F, C, S, H, G1, G2, G3 at 23:5, 1 at most",
    ];
    assert_eq!(reported, expected.map(|fault| format!("{EXAMPLES}{fault}")));
}
