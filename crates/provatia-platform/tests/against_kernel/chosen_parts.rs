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
use crate::wrong_answers::with_a_cost;

/// The package of a test of the parts `physics`, of 60 minutes, and `biology`,
/// of 40, each of which a candidate takes when `SUBJECTS` names it, and
/// `core`, of 30, which everyone takes. Without a value, `SUBJECTS` names the
/// parts `default`.
pub(crate) fn subjects(default: &[&str]) -> Vec<(String, Vec<u8>)> {
    let mut parts = String::new();
    for (number, (part, seconds)) in
        (1..).zip([("physics", 3_600), ("biology", 2_400), ("core", 1_800)])
    {
        let condition = if part == "core" {
            String::new()
        } else {
            format!(
                r#"<qti-pre-condition><qti-member><qti-base-value base-type="identifier">{part}</qti-base-value><qti-variable identifier="SUBJECTS"/></qti-member></qti-pre-condition>"#
            )
        };
        write!(
            parts,
            r#"<qti-test-part identifier="{part}" navigation-mode="nonlinear" submission-mode="individual">{condition}<qti-time-limits max-time="{seconds}"/><qti-assessment-section identifier="S{number}" title="{part}" visible="true"><qti-assessment-item-ref identifier="I{number}" href="items/q{number}.xml"/></qti-assessment-section></qti-test-part>"#
        )
        .expect("a string is written to");
    }
    let mut named = String::new();
    for part in default {
        write!(named, "<qti-value>{part}</qti-value>").expect("a string is written to");
    }
    if !named.is_empty() {
        named = format!("<qti-default-value>{named}</qti-default-value>");
    }
    let files = with_test_parts(&numbered_package("subjects", 1..=3), &parts);
    with_test(&files, |test| {
        let declaration = format!(
            r#"<qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier">{named}</qti-context-declaration>"#
        );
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
    let files = with_a_cost(subjects(&[]));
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
            Some(
                json!({ "wrong_answer": "points", "sections": ["physics"], "no_answer": "nothing" })
            ),
            None
        ]
    );
    assert_eq!(
        longest().await,
        5_400,
        "the entry with physics is the longest"
    );
}

/// platform/admission#Time beside a part without a limit
#[tokio::test]
async fn a_candidate_reads_how_long_the_parts_with_a_limit_are_beside_one_without() {
    let files = with_test(&subjects(&[]), |test| {
        test.replace(r#"<qti-time-limits max-time="1800"/>"#, "")
    });
    let mut members = open_window();
    members["context_values"] = choosing(&["physics", "biology"]);
    let hours = |minutes: i64| from_now(time::Duration::minutes(minutes));
    let mut scheduled = members.clone();
    scheduled["part_schedule"] = json!([
        { "test_part": "physics", "opens_at": hours(-10), "closes_at": hours(50) },
        { "test_part": "biology", "opens_at": hours(50), "closes_at": hours(90) },
        { "test_part": "core", "opens_at": hours(90), "closes_at": hours(120) },
    ]);
    for (members, seconds) in [(members, Some(12_000)), (scheduled, None)] {
        let published = Published::of_members((&files, 1), &members).await;
        let entry = published.entry();
        let path = format!("/v1/examinations/{}/entries/{entry}", published.examination);
        let twice = json!({ "additional_seconds": { "physics": 3_600, "biology": 2_400 } });
        let changed = (published.instance)
            .patch(&path, &published.session, &twice)
            .await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

        let (read, _) = published.entered(entry).await;

        assert_eq!(read.get("maximum_seconds"), None);
        let limited = read.get("limited_parts_seconds");
        assert_eq!(limited.and_then(Value::as_u64), seconds);
    }
}

/// platform/admission#Candidate who chose nothing
#[tokio::test]
async fn a_candidate_without_a_choice_reads_the_time_of_the_parts_the_kernel_presents() {
    let both = &["physics", "biology"][..];
    for (default, of_entry, minutes, first) in [
        (&[][..], None, 30.0, "I3"),
        (both, None, 130.0, "I1"),
        (both, Some(choosing(&[])), 30.0, "I3"),
    ] {
        let published = Published::of_package(&subjects(default), 1).await;
        let entry = published.entry();
        if let Some(values) = of_entry {
            let path = format!("/v1/examinations/{}/entries/{entry}", published.examination);
            let change = json!({ "context_values": values });
            let changed = (published.instance)
                .patch(&path, &published.session, &change)
                .await;
            assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        }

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
