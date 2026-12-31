//! The test parts that a candidate takes, of a test in which candidates choose
//! some: the time and the hours that the candidate reads before the start, and
//! the time that staff read.

use std::fmt::Write as _;

use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::{
    Published, from_now, numbered_package, open_window, taken_attempt, with_test, with_test_parts,
};

/// The package of a test of the parts `physics`, of 60 minutes, and `biology`,
/// of 40, each of which a candidate takes when `SUBJECTS` names it, and
/// `core`, of 30, which everyone takes. Where they `ask_for_a_choice`, their
/// pre-conditions ask first whether `SUBJECTS` holds a value.
pub(crate) fn subjects(ask_for_a_choice: bool) -> Vec<(String, Vec<u8>)> {
    let mut parts = String::new();
    for (number, (part, seconds)) in
        (1..).zip([("physics", 3_600), ("biology", 2_400), ("core", 1_800)])
    {
        let member = format!(
            r#"<qti-member><qti-base-value base-type="identifier">{part}</qti-base-value><qti-variable identifier="SUBJECTS"/></qti-member>"#
        );
        let condition = match (part, ask_for_a_choice) {
            ("core", _) => String::new(),
            (_, false) => format!("<qti-pre-condition>{member}</qti-pre-condition>"),
            (_, true) => format!(
                r#"<qti-pre-condition><qti-and><qti-not><qti-is-null><qti-variable identifier="SUBJECTS"/></qti-is-null></qti-not>{member}</qti-and></qti-pre-condition>"#
            ),
        };
        write!(
            parts,
            r#"<qti-test-part identifier="{part}" navigation-mode="nonlinear" submission-mode="individual">{condition}<qti-time-limits max-time="{seconds}"/><qti-assessment-section identifier="S{number}" title="{part}" visible="true"><qti-assessment-item-ref identifier="I{number}" href="items/q{number}.xml"/></qti-assessment-section></qti-test-part>"#
        )
        .expect("a string is written to");
    }
    let files = with_test_parts(&numbered_package("subjects", 1..=3), &parts);
    with_test(&files, |test| {
        let declaration = r#"<qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier"/>"#;
        test.replacen("<qti-test-part", &format!("{declaration}<qti-test-part"), 1)
    })
}

/// The context values that name `chosen`.
pub(crate) fn choosing(chosen: &[&str]) -> Value {
    json!({ "SUBJECTS": { "list": { "identifier": chosen } } })
}

/// The minutes of an attempt that the candidate of `entry` reads, and the test
/// parts whose hours they read.
async fn read(published: &Published, entry: EntryId) -> (f64, Vec<String>) {
    let (read, _) = published.entered(entry).await;
    let parts = read["part_schedule"].as_array().expect("a schedule");
    (
        read["maximum_seconds"].as_f64().expect("a time") / 60.0,
        parts
            .iter()
            .map(|part| part["test_part"].as_str().expect("a test part").to_owned())
            .collect(),
    )
}

/// `files`, a wrong answer to whose first question takes a point away.
fn with_a_cost(mut files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let question = files.iter_mut().find(|(path, _)| path == "items/q1.xml");
    let (_, question) = question.expect("the first question");
    let costing = String::from_utf8(question.clone())
        .expect("the question is UTF-8")
        .replace(
            r#"base-type="identifier"/>"#,
            r#"base-type="identifier"><qti-mapping default-value="-1"><qti-map-entry map-key="A" mapped-value="4"/></qti-mapping></qti-response-declaration>"#,
        )
        .replace(
            "</qti-item-body>",
            r#"</qti-item-body><qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>"#,
        );
    *question = costing.into_bytes();
    files
}

/// platform/admission#Subjects that an entry or its examination names
/// platform/admission#Longest of three entries
#[tokio::test]
async fn a_candidate_reads_the_time_and_the_hours_of_the_parts_they_take() {
    let hours = |minutes: i64| from_now(time::Duration::minutes(minutes));
    let mut members = open_window();
    members["context_values"] = choosing(&["biology"]);
    members["part_schedule"] = json!([
        { "test_part": "physics", "opens_at": hours(-10), "closes_at": hours(50) },
        { "test_part": "biology", "opens_at": hours(50), "closes_at": hours(90) },
        { "test_part": "core", "opens_at": hours(90), "closes_at": hours(120) },
    ]);
    let files = with_a_cost(subjects(true));
    let published = Published::of_members((&files, 3), &members).await;
    let longest = async || published.read().await["maximum_seconds"].clone();
    assert_eq!(longest().await, 4_200, "every entry takes biology and core");
    let [own, of_all, none] = [0, 1, 2].map(|position| published.codes[position].0);
    for (entry, chosen) in [(own, &["physics"][..]), (none, &[])] {
        let path = format!("/v1/examinations/{}/entries/{entry}", published.examination);
        let changed = published
            .instance
            .patch(
                &path,
                &published.session,
                &json!({ "context_values": choosing(chosen) }),
            )
            .await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    }

    let taken = |minutes: f64, parts: &[&str]| {
        let parts: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
        (minutes, parts)
    };
    assert_eq!(
        read(&published, own).await,
        taken(90.0, &["physics", "core"])
    );
    assert_eq!(
        read(&published, of_all).await,
        taken(70.0, &["biology", "core"])
    );
    assert_eq!(read(&published, none).await, taken(30.0, &["core"]));
    let mut costs = Vec::new();
    for entry in [own, of_all] {
        costs.push(published.entered(entry).await.0.get("penalty").cloned());
    }
    assert_eq!(
        costs,
        [
            Some(json!({ "sections": ["physics"], "spares_blanks": true })),
            None
        ]
    );
    assert_eq!(
        longest().await,
        5_400,
        "the entry with physics is the longest"
    );
}

/// platform/admission#Candidate who chose nothing
#[tokio::test]
async fn a_candidate_without_a_choice_reads_the_time_of_the_parts_the_kernel_presents() {
    for (ask_for_a_choice, minutes, first) in [(true, 30.0, "I3"), (false, 130.0, "I1")] {
        let published = Published::of_package(&subjects(ask_for_a_choice), 1).await;
        let entry = published.entry();

        let (read, _) = read(&published, entry).await;
        let of_all = published.read().await["maximum_seconds"].clone();
        let (token, attempt) = taken_attempt(&published, &published.started(entry).await).await;
        let begun = provatia_kernel_testing::send_as_candidate(
            &token,
            Method::GET,
            &["v1", "attempts", &attempt, "item"],
            None,
        )
        .await;

        assert_eq!(begun["position"], first, "{begun}");
        assert_eq!((read, of_all.as_f64()), (minutes, Some(minutes * 60.0)));
    }
}

/// A package of `sections` of one part, "Verbal", each a title and whether
/// candidates see it, of one question each: a wrong answer takes a point of the
/// first by its mapping, of the second by a rule that is not read, and none of
/// the third.
fn verbal(sections: &[(&str, bool, u32)]) -> Vec<(String, Vec<u8>)> {
    let sections = sections.iter().map(|(title, visible, item)| {
        format!(
            r#"<qti-assessment-section identifier="S{item}" title="{title}" visible="{visible}"><qti-assessment-item-ref identifier="I{item}" href="items/q{item}.xml"/></qti-assessment-section>"#
        )
    });
    let part = format!(
        r#"<qti-test-part identifier="verbal" title="Verbal" navigation-mode="nonlinear" submission-mode="individual">{}</qti-test-part>"#,
        sections.collect::<String>()
    );
    let mut files = with_a_cost(with_test_parts(&numbered_package("verbal", 1..=3), &part));
    let question = files.iter_mut().find(|(path, _)| path == "items/q2.xml");
    let (_, question) = question.expect("the second question");
    let subtracting = String::from_utf8(question.clone())
        .expect("the question is UTF-8")
        .replace(
            "</qti-item-body>",
            r#"</qti-item-body><qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-subtract><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-subtract></qti-set-outcome-value></qti-response-processing>"#,
        );
    *question = subtracting.into_bytes();
    files
}

/// platform/admission#Points that may be taken in another section
/// platform/admission#Points taken in a section that candidates are not to see
#[tokio::test]
async fn a_candidate_reads_no_place_that_is_not_known_or_not_for_them() {
    for (sections, penalty) in [
        (
            [("Words", true, 1), ("Passages", true, 2)],
            json!({ "sections": [], "spares_blanks": false }),
        ),
        (
            [("Words", true, 3), ("On trial", false, 1)],
            json!({ "sections": ["Verbal"], "spares_blanks": true }),
        ),
    ] {
        let published = Published::of_package(&verbal(&sections), 1).await;
        let (read, _) = published.entered(published.entry()).await;
        assert_eq!(read["penalty"], penalty, "{sections:?}");
    }
}
