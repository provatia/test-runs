//! What one answer gives the score of an item, from the worst to the best.

use provatia_qti::AssessmentItem;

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

/// What the worst and the best answer give, by each range, to the item that
/// has `declarations`, `body`, and `processing`.
fn scores(declarations: &str, body: &str, processing: &str) -> Vec<[f64; 2]> {
    let document = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">{declarations}<qti-item-body>{body}</qti-item-body>{processing}</qti-assessment-item>"#
    );
    let item = AssessmentItem::read(&document).unwrap_or_else(|error| panic!("{error}"));
    let scores = item.answer_scores().into_iter();
    scores.map(|of| [of.minimum, of.maximum]).collect()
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

    // One value is all that the bounds of its mapping hold for.
    let bounded = of_one(&mapping(r#" lower-bound="2" upper-bound="4""#)) + SCORE;
    assert_eq!(scores(&bounded, &body, &rules(&set(map))), [[2.0, 4.0]]);
}

/// qti/content-inspection#Answer that a person scores
#[test]
fn a_score_from_outside_gives_its_declared_range_and_an_item_without_one_nothing() {
    let essay = |bounds: &str| {
        let score = format!(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human"{bounds}/>"#
        );
        scores(&score, "<p>Write.</p>", "")
    };
    assert_eq!(
        essay(r#" normal-minimum="0" normal-maximum="9""#),
        [[0.0, 9.0]]
    );
    let none: [[f64; 2]; 0] = [];
    assert_eq!(essay(""), none);
    assert_eq!(scores("", "<p>Read.</p>", ""), none);
}
