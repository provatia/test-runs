//! What one answer gives the score of an item, from the worst to the best.

use provatia_qti::Cost::{NotShown, Nothing, Points};
use provatia_qti::{AssessmentItem, Cost, Penalty};

/// An option of each of `identifiers` for the response `response`, of which
/// `most` may be chosen, or any number where that is 0.
fn choice(response: &str, most: u32, identifiers: &[&str]) -> String {
    let options = identifiers.iter().map(|identifier| {
        format!(r#"<qti-simple-choice identifier="{identifier}">x</qti-simple-choice>"#)
    });
    let options: String = options.collect();
    format!(
        r#"<qti-choice-interaction response-identifier="{response}" max-choices="{most}">{options}</qti-choice-interaction>"#
    )
}

/// The declaration of `RESPONSE` with a mapping of `entries`, each a value and
/// what it gives, and of any other value to `other`.
fn mapped(cardinality: &str, entries: &[(&str, &str)], other: &str) -> String {
    let entries = entries
        .iter()
        .map(|(key, value)| format!(r#"<qti-map-entry map-key="{key}" mapped-value="{value}"/>"#));
    let entries: String = entries.collect();
    format!(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="identifier"><qti-correct-response><qti-value>B</qti-value></qti-correct-response><qti-mapping default-value="{other}">{entries}</qti-mapping></qti-response-declaration>"#
    )
}

/// The processing by the standard template `name`.
fn template(name: &str) -> String {
    format!(
        r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/{name}.xml"/>"#
    )
}

/// The processing by `rules`.
fn rules(rules: &str) -> String {
    format!("<qti-response-processing>{rules}</qti-response-processing>")
}

/// The rule that gives the score `value`, an expression.
fn set(value: &str) -> String {
    format!(r#"<qti-set-outcome-value identifier="SCORE">{value}</qti-set-outcome-value>"#)
}

/// The rule that adds `value`, an expression, to the score.
fn add(value: &str) -> String {
    set(&format!(
        r#"<qti-sum><qti-variable identifier="SCORE"/>{value}</qti-sum>"#
    ))
}

/// A number as an expression.
fn points(points: &str) -> String {
    format!(r#"<qti-base-value base-type="float">{points}</qti-base-value>"#)
}

/// The condition of `branches`, after one that leaves the score at 0 where
/// `response` is NULL.
fn answered(response: &str, branches: &str) -> String {
    format!(
        r#"<qti-response-condition><qti-response-if><qti-is-null><qti-variable identifier="{response}"/></qti-is-null>{}</qti-response-if>{branches}</qti-response-condition>"#,
        set(&points("0"))
    )
}

/// The branch of a response equal to the correct one, with `rule`.
fn if_right(response: &str, rule: &str) -> String {
    format!(
        r#"<qti-response-else-if><qti-match><qti-variable identifier="{response}"/><qti-correct identifier="{response}"/></qti-match>{rule}</qti-response-else-if>"#
    )
}

/// The branch of any other response, with `rule`.
fn otherwise(rule: &str) -> String {
    format!("<qti-response-else>{rule}</qti-response-else>")
}

const SCORE: &str =
    r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#;

/// The item that has `declarations`, `body`, and `processing`.
fn item(declarations: &str, body: &str, processing: &str) -> AssessmentItem {
    let document = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">{declarations}<qti-item-body>{body}</qti-item-body>{processing}</qti-assessment-item>"#
    );
    AssessmentItem::read(&document).unwrap_or_else(|error| panic!("{error}"))
}

/// What the worst and the best answer to `item` give, by each range.
fn ranges(item: &AssessmentItem) -> Vec<[f64; 2]> {
    let scores = item.answer_scores().into_iter();
    scores.map(|of| [of.minimum, of.maximum]).collect()
}

/// The ranges of the item that has `declarations`, `body`, and `processing`.
fn scores(declarations: &str, body: &str, processing: &str) -> Vec<[f64; 2]> {
    ranges(&item(declarations, body, processing))
}

/// qti/content-inspection#Points of each option
/// qti/content-inspection#Wrong options that cost points
/// qti/content-inspection#Several options, each of them right
#[test]
fn a_mapping_gives_what_each_option_that_a_candidate_can_choose_gives() {
    let every = [("A", "1"), ("B", "1"), ("C", "1")];
    for (entries, other, of_one, of_several) in [
        (
            &[("A", "1"), ("B", "5"), ("C", "3")][..],
            "0",
            [1.0, 5.0],
            [0.0, 5.0],
        ),
        (&[("A", "1"), ("B", "5")], "0", [0.0, 5.0], [0.0, 5.0]),
        (&[("B", "4")], "-1", [-1.0, 4.0], [-1.0, 4.0]),
        (&every, "-1", [1.0, 1.0], [-1.0, 1.0]),
        (&[("B", "4"), ("D", "-3")], "-0", [0.0, 4.0], [0.0, 4.0]),
    ] {
        for (cardinality, most, expected) in [("single", 1, of_one), ("multiple", 0, of_several)] {
            let body = choice("RESPONSE", most, &["A", "B", "C"]);
            let declarations = mapped(cardinality, entries, other) + SCORE;
            for processing in [
                template("map_response"),
                rules(&answered(
                    "RESPONSE",
                    &otherwise(&set(r#"<qti-map-response identifier="RESPONSE"/>"#)),
                )),
            ] {
                assert_eq!(
                    scores(&declarations, &body, &processing),
                    [expected],
                    "{cardinality} {entries:?}, any other {other}: {processing}"
                );
            }
            // The whole response is compared, and the mapping is not read.
            assert_eq!(
                scores(&declarations, &body, &template("match_correct")),
                [[0.0, 1.0]]
            );
        }
    }
}

/// qti/content-inspection#Lower bound beside one value
/// qti/content-inspection#Lower bound of a container that holds one value
#[test]
fn the_bounds_of_a_mapping_hold_for_what_a_whole_container_gives() {
    let bounds = r#"default-value="-1" lower-bound="0" upper-bound="0.5""#;
    // The cardinality, how many of the options may be chosen, and what one
    // gives.
    for (cardinality, most, expected) in [
        ("single", 1, [-1.0, 1.0]),
        ("multiple", 1, [0.0, 0.5]),
        ("multiple", 0, [-1.0, 1.0]),
    ] {
        let mapped = mapped(cardinality, &[("A", "1"), ("B", "-1")], "-1");
        let declarations = mapped.replace(r#"default-value="-1""#, bounds) + SCORE;
        let body = choice("RESPONSE", most, &["A", "B"]);
        assert_eq!(
            scores(&declarations, &body, &template("map_response")),
            [expected],
            "{cardinality}, of which {most} may be chosen"
        );
    }

    // The default is out of the reach of a container of one option, too.
    let each_right = mapped("multiple", &[("A", "1"), ("B", "1")], "-1") + SCORE;
    let body = choice("RESPONSE", 1, &["A", "B"]);
    assert_eq!(
        scores(&each_right, &body, &template("map_response")),
        [[1.0, 1.0]]
    );
}

/// qti/content-inspection#Cost that rules set
/// qti/content-inspection#Rules that multiply
#[test]
fn rules_give_what_they_set_or_add_for_a_response() {
    let of = |response| {
        format!(
            r#"<qti-response-declaration identifier="{response}" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>A</qti-value></qti-correct-response></qti-response-declaration>"#
        )
    };
    let two = of("R1") + &of("R2") + SCORE;
    let body = choice("R1", 1, &["A", "B"]) + &choice("R2", 1, &["A", "B"]);
    let part = |response, right, wrong: Option<&str>| {
        let wrong = wrong.map(|wrong| otherwise(&add(&points(wrong))));
        let right = if_right(response, &add(&points(right)));
        answered(response, &(right + &wrong.unwrap_or_default()))
    };
    for (processing, expected) in [
        // The score is set to 0 before what the answer gives.
        (
            set(&points("0")) + &part("R1", "4", Some("-1")),
            &[[-1.0, 4.0]][..],
        ),
        // One question, whose wrong answer costs 1 point, and none.
        (
            answered(
                "R1",
                &(if_right("R1", &set(&points("4"))) + &otherwise(&set(&points("-1")))),
            ),
            &[[-1.0, 4.0]],
        ),
        (part("R1", "4", None), &[[0.0, 4.0]]),
        // Two questions, alike, of other points, and of another cost.
        (
            part("R1", "4", Some("-1")) + &part("R2", "4", Some("-1")),
            &[[-1.0, 4.0]],
        ),
        (
            part("R1", "2", None) + &part("R2", "3", None),
            &[[0.0, 2.0], [0.0, 3.0]],
        ),
        (
            part("R1", "4", Some("-1")) + &part("R2", "4", None),
            &[[-1.0, 4.0], [0.0, 4.0]],
        ),
        // What is not added up from numbers and mappings is not known.
        (
            set(&format!(
                "<qti-product>{}{}</qti-product>",
                points("2"),
                points("-1")
            )),
            &[],
        ),
        // Another outcome is none of the score.
        (
            part("R1", "4", None)
                + r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">E</qti-base-value></qti-set-outcome-value>"#,
            &[[0.0, 4.0]],
        ),
    ] {
        let feedback = r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#;
        assert_eq!(
            scores(&(two.clone() + feedback), &body, &rules(&processing)),
            expected,
            "{processing}"
        );
    }
}

/// qti/content-inspection#Branch for each option
/// qti/content-inspection#Branch for every answer
#[test]
fn rules_that_do_not_show_what_every_answer_gives_are_not_known() {
    let of_one = |mapping: &str| {
        format!(
            r#"<qti-response-declaration identifier="R" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>B</qti-value></qti-correct-response>{mapping}</qti-response-declaration>"#
        )
    };
    let mapping = |attributes: &str| {
        format!(
            r#"<qti-mapping{attributes}><qti-map-entry map-key="A" mapped-value="1"/><qti-map-entry map-key="B" mapped-value="5"/></qti-mapping>"#
        )
    };
    let every = mapping("");
    let is = |option: &str| {
        format!(
            r#"<qti-match><qti-variable identifier="R"/><qti-base-value base-type="identifier">{option}</qti-base-value></qti-match>"#
        )
    };
    let null = r#"<qti-is-null><qti-variable identifier="R"/></qti-is-null>"#;
    let answers = &format!("<qti-not>{null}</qti-not>");
    let only_if = |test: &str, rule: &str, rest: &str| {
        format!(
            "<qti-response-condition><qti-response-if>{test}{rule}</qti-response-if>{rest}</qti-response-condition>"
        )
    };
    let or_if = |test: &str, rule: &str| {
        format!("<qti-response-else-if>{test}{rule}</qti-response-else-if>")
    };
    let map = r#"<qti-map-response identifier="R"/>"#;
    let (one, five) = (set(&points("1")), set(&points("5")));
    let score_is_high = format!(
        r#"<qti-gt><qti-variable identifier="SCORE"/>{}</qti-gt>"#,
        points("3")
    );
    let is_late = r#"<qti-gt><qti-variable identifier="numAttempts"/><qti-base-value base-type="integer">1</qti-base-value></qti-gt>"#;
    let body = choice("R", 1, &["A", "B"]);
    let read = |score: &str, processing: &str| {
        scores(&(of_one(&every) + score), &body, &rules(processing))
    };
    for unclear in [
        // Each option has a branch or a rule of its own, and none gives 0.
        only_if(&is("A"), &one, &or_if(&is("B"), &five)),
        only_if(
            &is("A"),
            &one,
            &(or_if(&is("B"), &five) + &otherwise(&set(&points("0")))),
        ),
        only_if(&is("A"), &add(&points("1")), "") + &only_if(&is("B"), &add(&points("5")), ""),
        // Every answer passes the test, or none does.
        only_if(answers, &set(map), ""),
        only_if(&format!("<qti-or>{answers}{}</qti-or>", is("A")), &five, ""),
        only_if(
            &format!("<qti-and>{null}{}</qti-and>", is("A")),
            &five,
            &otherwise(&set(map)),
        ),
        // What a rule gives stands beside, or in the place of, another's.
        one.clone() + &only_if(&is("B"), &five, ""),
        add(&points("1")) + &only_if(&is("B"), &add(&points("4")), ""),
        set(&format!("<qti-sum>{map}{}</qti-sum>", points("1"))),
        // The test is of something else than the answer.
        set(map) + &only_if(&score_is_high, &set(&points("3")), ""),
        only_if(is_late, &five, ""),
    ] {
        let none: [[f64; 2]; 0] = [];
        assert_eq!(read(SCORE, &unclear), none, "{unclear}");
    }

    // A score that starts at a number other than 0 is what a wrong answer has.
    let from = |number: &str| {
        format!(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"><qti-default-value><qti-value>{number}</qti-value></qti-default-value></qti-outcome-declaration>"#
        )
    };
    let right = only_if(&is("B"), &five, "");
    assert_eq!(read(&from("0"), &right), [[0.0, 5.0]]);
    let none: [[f64; 2]; 0] = [];
    assert_eq!(read(&from("1"), &right), none);

    // Feedback for each option leaves what is known of the score.
    let show = r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">E</qti-base-value></qti-set-outcome-value>"#;
    let feedback = only_if(&is("A"), show, &or_if(&is("B"), show));
    let shown = r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#;
    let shown = SCORE.to_owned() + shown;
    assert_eq!(read(&shown, &(right + &feedback)), [[0.0, 5.0]]);
}

/// qti/content-inspection#Right answer worth the greatest score
/// qti/content-inspection#Right answer worth nothing
/// qti/content-inspection#Wrong answer that keeps a point
#[test]
fn the_template_of_common_cartridge_gives_the_right_answer_the_greatest_score() {
    let outcome = |identifier: &str, base_type: &str, default: &str| {
        let default = match default {
            "" => String::new(),
            of => format!("<qti-default-value><qti-value>{of}</qti-value></qti-default-value>"),
        };
        format!(
            r#"<qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="{base_type}">{default}</qti-outcome-declaration>"#
        )
    };
    let set_by_template = |outcome: &str| {
        format!(
            r#"<qti-template-processing><qti-set-default-value identifier="{outcome}"><qti-base-value base-type="float">5</qti-base-value></qti-set-default-value></qti-template-processing>"#
        )
    };
    let (sets_most, sets_start) = (set_by_template("MAXSCORE"), set_by_template("SCORE"));
    // The defaults of MAXSCORE and of SCORE, template processing, what an
    // answer gives, and whether that scores nobody.
    let cases = [
        ("5", "", "", Some([0.0, 5.0]), false),
        ("5", "1", "", Some([1.0, 5.0]), false),
        ("", "", "", Some([0.0, 0.0]), true),
        ("0", "", "", Some([0.0, 0.0]), true),
        ("", "1", "", Some([0.0, 1.0]), false),
        ("0", "-1", "", Some([-1.0, 0.0]), true),
        ("", "", &sets_most, None, false),
        ("", "", &sets_start, None, false),
    ];
    let item_of = |most: &str, start: &str, processing: &str, options: &[&str]| {
        item(
            &[
                &mapped("single", &[("B", "1")], "0"),
                &outcome("SCORE", "float", start),
                &outcome("MAXSCORE", "float", most),
                &outcome("FEEDBACKBASIC", "identifier", ""),
                processing,
            ]
            .concat(),
            &choice("RESPONSE", 1, options),
            &template("CC2_match_basic"),
        )
    };
    for (most, start, processing, expected, scores_nobody) in cases {
        let item = item_of(most, start, processing, &["A", "B"]);
        let expected: Vec<_> = expected.into_iter().collect();
        let case = format!("{most:?}, from {start:?}: {processing}");
        assert_eq!(ranges(&item), expected, "{case}");
        assert_eq!(item.scores_nobody(), scores_nobody, "{case}");
    }

    // The right answer, `B`, is no option: a wrong one keeps what SCORE holds.
    for (start, scores_nobody) in [("0", true), ("1", false)] {
        let keyless = item_of("5", start, "", &["A", "C"]);
        assert_eq!(keyless.scores_nobody(), scores_nobody, "from {start}");
    }
}

/// qti/content-inspection#Answer that a person scores
/// qti/content-inspection#Answer that a program scores
#[test]
fn a_score_from_outside_gives_its_declared_range_and_an_item_without_one_nothing() {
    let from = |scorer: &str, bounds: &str| {
        let score = format!(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="{scorer}"{bounds}/>"#
        );
        scores(&score, "<p>Write.</p>", "")
    };
    let greatest = r#" normal-maximum="9""#;
    let both = r#" normal-minimum="-1" normal-maximum="9""#;
    let none: [[f64; 2]; 0] = [];
    assert_eq!(from("human", greatest), [[0.0, 9.0]]);
    assert_eq!(from("externalMachine", greatest), none);
    for scorer in ["human", "externalMachine"] {
        assert_eq!(from(scorer, both), [[-1.0, 9.0]], "{scorer}");
        assert_eq!(from(scorer, ""), none, "{scorer}");
    }
    assert_eq!(scores("", "<p>Read.</p>", ""), none);
}

/// The declaration of a `SCORE` of the greatest value `greatest`, with `more`
/// attributes.
fn worth(greatest: &str, more: &str) -> String {
    format!(
        r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{greatest}"{more}/>"#
    )
}

/// qti/content-inspection#Options worth a part of the points
/// qti/content-inspection#Right answer worth less than the greatest score
#[test]
fn an_item_scores_in_part_where_a_template_gives_less_than_its_greatest_score() {
    let in_part = |declarations: &str, processing: &str| {
        let body = choice("RESPONSE", 1, &["A", "B", "C"]);
        item(declarations, &body, processing).scores_in_part()
    };
    let score = |greatest: &str| worth(greatest, "");
    let of_each = mapped("single", &[("A", "2"), ("B", "4"), ("C", "0")], "0");
    let of_one = mapped("single", &[("B", "4")], "-1");
    for (declarations, processing, expected) in [
        (of_each.clone() + &score("4"), "map_response", true),
        (of_one.clone() + &score("4"), "map_response", false),
        (of_one.clone() + &score("5"), "map_response", true),
        (of_one.clone() + &score("1"), "match_correct", false),
        (of_one.clone() + &score("4"), "match_correct", true),
        // No greatest score is declared, of which another would be a part.
        (of_each + SCORE, "map_response", false),
    ] {
        assert_eq!(
            in_part(&declarations, &template(processing)),
            expected,
            "{declarations} {processing}"
        );
    }
}

/// qti/content-inspection#Right option beside a wrong one
#[test]
fn an_item_scores_in_part_where_a_wrong_option_beside_the_right_one_leaves_some_points() {
    let right = ("B", "4");
    let taking = [("A", "-1"), right, ("C", "-6")];
    let taking_all = [("A", "-4"), right, ("C", "-6")];
    for (cardinality, most, entries, other, expected) in [
        ("multiple", 0, &taking[..], "0", true),
        ("multiple", 1, &taking, "0", false),
        ("single", 1, &taking, "0", false),
        ("multiple", 2, &taking_all, "0", false),
        ("multiple", 2, &[right], "-1", true),
        ("multiple", 2, &[right], "-4", false),
        // Every option has an entry, so that none is worth the default.
        ("multiple", 2, &taking_all, "-1", false),
        ("multiple", 0, &taking, r#"0" lower-bound="4"#, false),
        ("multiple", 0, &[right], r#"0" upper-bound="2"#, true),
    ] {
        let declarations = mapped(cardinality, entries, other) + &worth("4", "");
        let body = choice("RESPONSE", most, &["A", "B", "C"]);
        assert_eq!(
            item(&declarations, &body, &template("map_response")).scores_in_part(),
            expected,
            "{most} of {declarations}"
        );
    }
}

/// qti/content-inspection#Point outside the areas
#[test]
fn an_item_scores_in_part_where_a_point_beside_an_area_or_a_bound_gives_less() {
    let everywhere = r#"<qti-area-map-entry shape="default" coords="0,0,0,0" mapped-value="0"/>"#;
    for (cardinality, attributes, last, expected) in [
        ("single", r#"default-value="0""#, "", false),
        ("single", r#"default-value="0.5""#, "", true),
        ("single", r#"default-value="0.5""#, everywhere, false),
        ("multiple", r#"default-value="0" upper-bound="2""#, "", true),
        // Bounds are those of a container alone.
        ("single", r#"default-value="0" upper-bound="2""#, "", false),
    ] {
        let declarations = format!(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="point"><qti-area-mapping {attributes}><qti-area-map-entry shape="circle" coords="5,5,5" mapped-value="4"/>{last}</qti-area-mapping></qti-response-declaration>"#
        ) + &worth("4", "");
        let of = item(
            &declarations,
            "<p>Mark.</p>",
            &template("map_response_point"),
        );
        assert_eq!(of.scores_in_part(), expected, "{declarations}");
    }
}

/// qti/content-inspection#Points for each gap
/// qti/content-inspection#Points for all or nothing
#[test]
fn an_item_scores_in_part_where_a_rule_gives_a_part_that_stays() {
    let responses = ["FIRST", "SECOND"].map(|identifier| {
        format!(
            r#"<qti-response-declaration identifier="{identifier}" cardinality="single" base-type="string"><qti-correct-response><qti-value>x</qti-value></qti-correct-response></qti-response-declaration>"#
        )
    });
    let if_right = |response: &str, rule: &str| {
        format!(
            r#"<qti-response-condition><qti-response-if><qti-match><qti-variable identifier="{response}"/><qti-correct identifier="{response}"/></qti-match>{rule}</qti-response-if></qti-response-condition>"#
        )
    };
    let of_each = if_right("FIRST", &add(&points("1"))) + &if_right("SECOND", &add(&points("1")));
    let unless_all = format!(
        r#"<qti-response-condition><qti-response-if><qti-lt><qti-variable identifier="SCORE"/>{}</qti-lt>{}</qti-response-if></qti-response-condition>"#,
        points("2"),
        set(&points("0"))
    );
    let by_branch = if_right("FIRST", &set(&points("2"))).replace(
        "</qti-response-if>",
        &format!("</qti-response-if>{}", otherwise(&set(&points("0.5")))),
    );
    let looked_up = worth("2", "").replace(
        "/>",
        r#"><qti-match-table><qti-match-table-entry source-value="1" target-value="0.5"/><qti-match-table-entry source-value="2" target-value="2"/></qti-match-table></qti-outcome-declaration>"#,
    );
    let look_up = r#"<qti-lookup-outcome-value identifier="SCORE"><qti-base-value base-type="integer">1</qti-base-value></qti-lookup-outcome-value>"#;
    let score = worth("2", "");
    for (score, rules_of, expected) in [
        (&score, of_each.clone(), true),
        (&score, of_each + &unless_all, false),
        (&score, by_branch, true),
        (&score, if_right("FIRST", &set(&points("2"))), false),
        (&looked_up, look_up.to_owned(), true),
    ] {
        let declarations = responses.concat() + score;
        let of = item(&declarations, "<p>Write.</p>", &rules(&rules_of));
        assert_eq!(of.scores_in_part(), expected, "{rules_of}");
    }
}

/// qti/content-inspection#Points that a person gives
#[test]
fn a_score_from_outside_is_given_in_part_and_one_that_a_rule_makes_of_a_mark_is_not() {
    let human = r#" external-scored="human""#;
    let by_hand = item(&worth("1", human), "<p>Write.</p>", "");
    assert!(by_hand.scores_in_part());
    let mark = worth("5", human).replace("SCORE", "MARK");
    let from_three = format!(
        r#"<qti-response-condition><qti-response-if><qti-gte><qti-variable identifier="MARK"/>{}</qti-gte>{}</qti-response-if></qti-response-condition>"#,
        points("3"),
        set(&points("1"))
    );
    let by_rule = item(
        &(worth("1", "") + &mark),
        "<p>Write.</p>",
        &rules(&from_three),
    );
    assert!(!by_rule.scores_in_part());
}

/// What a wrong answer takes, and no answer.
fn takes(wrong_answer: Cost, no_answer: Cost) -> Penalty {
    Penalty {
        wrong_answer,
        no_answer,
    }
}

/// qti/content-inspection#No answer whose number is computed
/// qti/content-inspection#No answer whose rules do not show their number
#[test]
fn what_no_answer_takes_is_read_where_its_rule_adds_and_subtracts() {
    let null = r#"<qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null>"#;
    let so_far = r#"<qti-variable identifier="SCORE"/>"#;
    let less =
        |from: &str, taken: &str| format!("<qti-subtract>{from}{}</qti-subtract>", points(taken));
    let times = |factor: &str| {
        format!(
            "<qti-product>{}{}</qti-product>",
            points("1"),
            points(factor)
        )
    };
    let nested = format!(
        "<qti-response-condition><qti-response-if>{null}{}</qti-response-if></qti-response-condition>",
        set(&points("-0.25"))
    );
    for (for_none, expected) in [
        (set(&less(&points("1"), "2")), Some(takes(Nothing, Points))),
        (set(&less(so_far, "1")), Some(takes(Nothing, Points))),
        (
            set(&format!(
                "<qti-sum>{so_far}{}</qti-sum>",
                less(&points("2"), "1")
            )),
            Some(takes(Points, Nothing)),
        ),
        (set(&times("1")), None),
        (set(&times("-1")), Some(takes(Nothing, NotShown))),
        (nested, Some(takes(Nothing, NotShown))),
    ] {
        let processing = rules(&format!(
            "<qti-response-condition><qti-response-if>{null}{for_none}</qti-response-if><qti-response-else>{}</qti-response-else></qti-response-condition>",
            set(r#"<qti-map-response identifier="RESPONSE"/>"#)
        ));
        let item = item(
            &(mapped("single", &[("A", "4")], "0") + SCORE),
            &choice("RESPONSE", 1, &["A", "B"]),
            &processing,
        );
        assert_eq!(item.penalty(), expected, "{for_none}");
    }
}

/// qti/content-inspection#Mapping of no answer
#[test]
fn a_greatest_score_below_0_counts_for_no_answer_only_where_the_rules_map_it() {
    // `CC2_map_response` reads the one and sets the other.
    let others = r#"<qti-outcome-declaration identifier="MAXSCORE" cardinality="single" base-type="float"/><qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#;
    let declared = mapped("multiple", &[("A", "1")], r#"0" upper-bound="-1"#) + SCORE + others;
    let by_rules = rules(&set(r#"<qti-map-response identifier="RESPONSE"/>"#));
    for (processing, no_answer) in [
        (template("map_response"), Nothing),
        (template("CC2_map_response"), Nothing),
        (by_rules, Points),
    ] {
        let item = item(&declared, &choice("RESPONSE", 0, &["A", "B"]), &processing);
        assert_eq!(
            item.penalty(),
            Some(takes(Points, no_answer)),
            "{processing}"
        );
    }
    // The bound holds for no answer where it does not for one value.
    let one = mapped("single", &[("A", "1")], r#"0" upper-bound="-1"#) + SCORE;
    let of_response = r#"<qti-map-response identifier="RESPONSE"/>"#;
    let least = format!("<qti-min>{of_response}{}</qti-min>", points("1"));
    for (processing, wrong_answer, no_answer) in [
        (set(of_response), Nothing, Points),
        (set(&least), NotShown, NotShown),
    ] {
        let item = item(
            &one,
            &choice("RESPONSE", 1, &["A", "B"]),
            &rules(&processing),
        );
        assert_eq!(
            item.penalty(),
            Some(takes(wrong_answer, no_answer)),
            "{processing}"
        );
    }
}

/// qti/content-inspection#Wrong options that take only what right ones gave
/// qti/content-inspection#Points taken for a value that no option has
#[test]
fn a_whole_response_that_cannot_give_less_than_0_takes_no_points() {
    let bounded = |least: &str| format!(r#"-1" lower-bound="{least}"#);
    let by_rules = rules(&set(r#"<qti-map-response identifier="RESPONSE"/>"#));
    let three = [("A", "1"), ("B", "1"), ("C", "0")];
    for (entries, default, penalty) in [
        (&three[..2], "-1".to_owned(), Some(takes(Points, Nothing))),
        (&three[..2], bounded("0"), None),
        (&three[..2], bounded("1"), None),
        (&three[..2], bounded("-1"), Some(takes(Points, Nothing))),
        (&three[..], "-1".to_owned(), None),
        (
            &[("A", "1"), ("B", "1"), ("C", "-1")],
            "0".to_owned(),
            Some(takes(Points, Nothing)),
        ),
    ] {
        let declared = mapped("multiple", entries, &default) + SCORE;
        let body = choice("RESPONSE", 0, &["A", "B", "C"]);
        for processing in [&template("map_response"), &by_rules] {
            let item = item(&declared, &body, processing);
            assert_eq!(item.penalty(), penalty, "{declared} {processing}");
        }
    }
    // The bounds are those of a container alone.
    let one = mapped("single", &three[..2], &bounded("0")) + SCORE;
    let item = item(
        &one,
        &choice("RESPONSE", 1, &["A", "B", "C"]),
        &template("map_response"),
    );
    assert_eq!(item.penalty(), Some(takes(Points, Nothing)));
}

/// qti/content-inspection#Wrong answer that costs, and none that does not
/// qti/content-inspection#Points for leaving a question open
/// qti/content-inspection#No answer that costs as a wrong one does
/// qti/content-inspection#No answer that alone costs
/// qti/content-inspection#Answer that is there from the start
/// qti/content-inspection#Points that a person takes away
#[test]
fn an_item_shows_that_a_wrong_answer_takes_points_and_whether_none_does() {
    let body = choice("RESPONSE", 1, &["A", "B", "C"]);
    let costing = mapped("single", &[("B", "4")], "-1");
    let judged = |start: &str, last: &str| {
        let right = format!(
            r#"<qti-{start}><qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match>{}</qti-{start}>"#,
            set(&points("4"))
        );
        right + &otherwise(&set(&points(last)))
    };
    let unasked = |last: &str| {
        let branches = judged("response-if", last);
        rules(&format!(
            "<qti-response-condition>{branches}</qti-response-condition>"
        ))
    };
    let blank = |points_for_none: &str, points_for_wrong: &str| {
        let none = set(&points(points_for_none));
        let branches = judged("response-else-if", points_for_wrong);
        rules(&format!(
            r#"<qti-response-condition><qti-response-if><qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null>{none}</qti-response-if>{branches}</qti-response-condition>"#
        ))
    };
    let start = |score: &str| {
        let score = format!(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"><qti-default-value><qti-value>{score}</qti-value></qti-default-value></qti-outcome-declaration>"#
        );
        score
            + r#"<qti-outcome-declaration identifier="MAXSCORE" cardinality="single" base-type="float"><qti-default-value><qti-value>4</qti-value></qti-default-value></qti-outcome-declaration><qti-outcome-declaration identifier="FEEDBACKBASIC" cardinality="single" base-type="identifier"/>"#
    };
    let marked = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="-2" normal-maximum="5"/>"#;
    let plain = SCORE.to_owned();
    let begun = costing.replace(
        "<qti-correct-response>",
        "<qti-default-value><qti-value>A</qti-value></qti-default-value><qti-correct-response>",
    );
    let by_template = r#"<qti-template-processing><qti-set-default-value identifier="RESPONSE"><qti-base-value base-type="identifier">A</qti-base-value></qti-set-default-value></qti-template-processing>"#;
    for declared in [begun + SCORE, costing.clone() + SCORE + by_template] {
        assert_eq!(
            item(&declared, &body, &template("map_response")).penalty(),
            Some(takes(Points, NotShown)),
            "an answer is there from the start: {declared}"
        );
    }
    for (outcomes, processing, penalty) in [
        (
            &plain,
            template("map_response"),
            Some(takes(Points, Nothing)),
        ),
        (&plain, template("match_correct"), None),
        (&plain, blank("0", "-1"), Some(takes(Points, Nothing))),
        (&plain, blank("-1", "-1"), Some(takes(Points, Points))),
        (&plain, blank("-1", "0"), Some(takes(Nothing, Points))),
        (&plain, blank("1.5", "0"), Some(takes(Points, Nothing))),
        (&plain, blank("1.5", "1.5"), None),
        (&plain, unasked("-1"), Some(takes(Points, Points))),
        (&plain, unasked("0"), None),
        (
            &start("-1"),
            template("CC2_match_basic"),
            Some(takes(Points, Points)),
        ),
        (&start("0"), template("CC2_match_basic"), None),
        (&marked.to_owned(), String::new(), None),
    ] {
        let item = item(&(costing.clone() + outcomes), &body, &processing);
        assert_eq!(item.penalty(), penalty, "{outcomes} {processing}");
    }
}

/// qti/content-inspection#No answer asked for after the right one
/// qti/content-inspection#Rules that do not show what they take away
/// qti/content-inspection#Rules that take nothing away
#[test]
fn an_item_whose_rules_are_not_read_may_take_points_only_where_they_hold_less_than_0() {
    let declared = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>B</qti-value></qti-correct-response></qti-response-declaration>"#;
    let is = |option: &str| {
        format!(
            r#"<qti-match><qti-variable identifier="RESPONSE"/><qti-base-value base-type="identifier">{option}</qti-base-value></qti-match>"#
        )
    };
    let judged = |test: &str, given: &str, otherwise: &str| {
        let (first, second) = (set(&points("4")), set(&points(given)));
        rules(&format!(
            "<qti-response-condition><qti-response-if>{}{first}</qti-response-if><qti-response-else-if>{test}{second}</qti-response-else-if><qti-response-else>{}</qti-response-else></qti-response-condition>",
            is("B"),
            set(&points(otherwise))
        ))
    };
    let null = r#"<qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null>"#;
    let any = format!("<qti-not>{null}</qti-not>");
    let less = |points_taken: &str| {
        let taken = points(points_taken);
        set(&format!(
            "<qti-sum>{}<qti-round>{taken}</qti-round></qti-sum>",
            points("1")
        ))
    };
    let subtracted = set(&format!(
        "<qti-subtract>{}{}</qti-subtract>",
        points("0"),
        points("1")
    ));
    let from = |outcome: &str, number: &str| {
        format!(
            r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="float"><qti-default-value><qti-value>{number}</qti-value></qti-default-value></qti-outcome-declaration>"#
        )
    };
    let areas = |other: &str| {
        format!(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point"><qti-area-mapping default-value="{other}"><qti-area-map-entry shape="circle" coords="5,5,5" mapped-value="1"/></qti-area-mapping></qti-response-declaration>"#
        )
    };
    // What another outcome takes is told of the test that counts it.
    let raw = rules(&(less("1") + &set(&points("-1")).replace("SCORE", "RAW")));
    let plain = declared.to_owned() + SCORE;
    let on_areas = template("map_response_point");
    let takes_points = |no_answer| Some(takes(Points, no_answer));
    let may = |no_answer| Some(takes(NotShown, no_answer));
    for (declarations, processing, expected) in [
        (&plain, judged(&any, "-1", "0"), takes_points(Nothing)),
        (&plain, judged(&any, "-1", "-2"), takes_points(Points)),
        (&plain, judged(null, "0", "-1"), takes_points(Nothing)),
        (&plain, judged(null, "-2", "-1"), takes_points(Points)),
        (&plain, judged(null, "0", "0"), None),
        (&plain, judged(&is("C"), "2", "0"), None),
        (&plain, judged(&is("C"), "2", "-1"), may(Points)),
        (&plain, rules(&less("1")), None),
        (&plain, rules(&less("-1")), may(NotShown)),
        (&plain, rules(&subtracted), may(Points)),
        (
            &(declared.to_owned() + &from("SCORE", "1")),
            judged(null, "0", "0"),
            None,
        ),
        (
            &(declared.to_owned() + &from("SCORE", "-1")),
            judged(null, "0", "0"),
            may(Nothing),
        ),
        (&(plain.clone() + &from("RAW", "0")), raw, None),
        (&(areas("0") + SCORE), on_areas.clone(), None),
        (&(areas("-1") + SCORE), on_areas.clone(), may(Nothing)),
        (
            &(areas(r#"0" upper-bound="-1"#) + SCORE),
            on_areas,
            may(Nothing),
        ),
    ] {
        let item = item(declarations, "<p>Which?</p>", &processing);
        assert_eq!(item.penalty(), expected, "{declarations} {processing}");
    }
}
