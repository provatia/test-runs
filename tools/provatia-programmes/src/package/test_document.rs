//! The test of the reference simulation: its declarations, its parts, and
//! when each part is presented.

use std::iter;

use quick_xml::escape::escape;

use super::directions::directions;
use super::element::{Element, document, element, empty};
use super::processing::{self, float, is_null, sum, variable};
use super::refusal::refusal;
use super::scores::{WEIGHT, outcome_processing, outcomes};
use super::{SCHEMA, item_identifier, item_path, versions};
use crate::Result;
use crate::cited::Cited;
use crate::estimates;
use crate::format_sheet::{FormatSheet, Part, Seconds, Section};
use crate::layout::Item;

/// The test of `sheet`: the context variable [`CHOSEN`] where a candidate
/// chooses parts, its [`outcomes`], its parts, as [`test_part`] writes them,
/// and its [`outcome_processing`]. The outcomes a candidate reads are declared
/// for the view `candidate`, each with its label as its `interpretation`, and
/// first, in the order in which candidates read them (interpretation INT-102
/// of the conformance suite).
pub(crate) fn test(name: &str, sheet: &FormatSheet) -> Result<String> {
    refusal(sheet)?;
    let chosen = sheet.parts.iter().any(|part| part.chosen.is_some());
    let chosen = chosen.then(|| {
        empty(format!(
            r#"qti-context-declaration identifier="{CHOSEN}" cardinality="multiple" base-type="identifier""#
        ))
    });
    let mut elements = Vec::from_iter(chosen);
    let mut outcomes = outcomes(sheet);
    for read in sheet.reported.iter().flat_map(|reported| reported.read()) {
        let place = outcomes.iter().position(|of| of.identifier == read.outcome);
        let place =
            place.ok_or_else(|| format!("reported: {} is no test outcome", read.outcome))?;
        let label = estimates::label(sheet, read);
        elements.push(outcomes.remove(place).declaration(Some(&label)));
    }
    elements.extend(outcomes.iter().map(|outcome| outcome.declaration(None)));
    elements.extend(time_limits(None, seconds(sheet.time_limit.as_ref()), false));
    for part in &sheet.parts {
        elements.push(test_part(sheet, part)?);
    }
    elements.push(outcome_processing(sheet)?);
    let title = escape(&sheet.programme);
    let tag = format!("qti-assessment-test {SCHEMA}\n    identifier=\"{name}\" title=\"{title}\"");
    Ok(document(&element(tag, elements)))
}

/// The test part of `part` of `sheet`: nonlinear unless the sheet says
/// linear, and submitted together, showing the feedback of its items after
/// the test, presented only where the candidate chose it if it is `chosen`
/// and where its routers lead to it if it has any, with its least time and
/// its time limit, and its sections.
fn test_part(sheet: &FormatSheet, part: &Part) -> Result<Element> {
    let navigation = if part.is_linear() {
        "linear"
    } else {
        "nonlinear"
    };
    let chosen = part.chosen.as_ref().map(|_| {
        // Whether the part is among those chosen is NULL where the candidate
        // chose nothing, and the guide has an engine skip a part whose
        // precondition "evaluates to false", so that one may present the part
        // where it is NULL.
        let any = element("qti-not", [is_null(CHOSEN)]);
        element("qti-and", [any, is_chosen(&part.identifier)])
    });
    let conditions = routed(sheet, part)?.into_iter().chain(chosen);
    let mut held: Vec<Element> = conditions
        .map(|condition| element("qti-pre-condition", [condition]))
        .collect();
    // Feedback shows after the test, in a part that submits together
    // (QTI 3.0.1 information model, sections 2.8.2 and 7.19.2), so the
    // review gives each explanation and the attempt none. The examination
    // says whether, and from when, its candidates read the solutions.
    held.push(empty(
        r#"qti-item-session-control show-feedback="true" show-solution="true""#,
    ));
    // A part that goes on to written answers after its spoken ones ends on
    // the second, and at its time.
    let late = part.sections.last().is_some_and(is_spoken);
    let least = seconds(part.minimum_time.as_ref());
    held.extend(time_limits(least, seconds(part.time_limit.as_ref()), late));
    for section in &part.sections {
        held.push(test_section(sheet, part, section)?);
    }
    let Part {
        identifier, title, ..
    } = part;
    let title = escape(title);
    let tag = format!(
        r#"qti-test-part identifier="{identifier}" title="{title}" navigation-mode="{navigation}" submission-mode="simultaneous""#
    );
    Ok(element(tag, held))
}

/// The section `section` of `part` of `sheet`, with its time limit, its
/// [`directions`], and its items.
fn test_section(sheet: &FormatSheet, part: &Part, section: &Section) -> Result<Element> {
    let with = |identifier: &str, visible: bool, held: Vec<Element>| {
        let title = escape(&section.title);
        let tag = format!(
            r#"qti-assessment-section identifier="{identifier}" title="{title}" visible="{visible}""#
        );
        element(tag, held)
    };
    let limits = time_limits(
        None,
        seconds(section.time_limit.as_ref()),
        is_spoken(section),
    );
    let shuffled = section.shuffled.as_ref();
    let shuffled = shuffled.map(|_| empty(r#"qti-ordering shuffle="true""#));
    let directions = directions(sheet, part, section);
    let held = limits.into_iter().chain(shuffled).chain(directions);
    let mut held: Vec<Element> = held.collect();
    for item in section.items()? {
        let references = item_references(section, &item);
        // A section the candidate does not see draws one version of the
        // question (QTI 3.0.1 information model, section 5.129), so that
        // each form keeps the kind of question at each place.
        if section.parallel_forms.is_some() {
            let drawn = empty(r#"qti-selection select="1""#);
            let versions = iter::once(drawn).chain(references).collect();
            held.push(with(&item_identifier(section, item.first), false, versions));
        } else {
            held.extend(references);
        }
    }
    Ok(with(&section.identifier, true, held))
}

/// The references to the versions of `item` of `section`, each with its time
/// limits and its weight.
fn item_references(section: &Section, item: &Item<'_>) -> Vec<Element> {
    let least = section.least_time_of(item);
    let limit = section.limit_of(item);
    let weight = section.weight_of(item);
    let weight = weight.map(|weight| {
        empty(format!(
            r#"qti-weight identifier="{WEIGHT}" value="{weight}""#
        ))
    });
    let held = time_limits(least, limit, item.kind.is_spoken()).into_iter();
    let held: Vec<Element> = held.chain(weight).collect();
    let reference = |identifier: String| {
        let path = item_path(&identifier);
        let tag = format!(r#"qti-assessment-item-ref identifier="{identifier}" href="{path}""#);
        element(tag, held.clone())
    };
    versions(section, item).into_iter().map(reference).collect()
}

/// Whether a question of `section` is answered by speaking.
fn is_spoken(section: &Section) -> bool {
    section.question_kinds.iter().any(|kind| kind.is_spoken())
}

/// The seconds of a time of the sheet.
fn seconds(time: Option<&Cited<Seconds>>) -> Option<u32> {
    time.map(|time| time.seconds.get())
}

/// The `least` time and the time `limit`, none where there is neither. A
/// submission after the limit still meets it where `late`: a recording that
/// the limit ends is sent after it.
fn time_limits(least: Option<u32>, limit: Option<u32>, late: bool) -> Option<Element> {
    let late = if late {
        r#" allow-late-submission="true""#
    } else {
        ""
    };
    let least = least.map(|least| format!(r#" min-time="{least}""#));
    let limit = limit.map(|limit| format!(r#" max-time="{limit}"{late}"#));
    let times: String = least.into_iter().chain(limit).collect();
    (!times.is_empty()).then(|| empty(format!("qti-time-limits{times}")))
}

/// The context variable that names the parts a candidate chose, by their
/// identifiers.
pub(crate) const CHOSEN: &str = "CHOSEN_PARTS";

/// Whether the candidate chose the part `part`: true or false, and NULL where
/// they chose nothing, which leaves the context variable NULL.
pub(super) fn is_chosen(part: &str) -> Element {
    element(
        "qti-member",
        [processing::identifier(part), variable(CHOSEN)],
    )
}

/// Whether the routers of `sheet` lead to `part`, if any does: the points of
/// their sections that count, and of those of the routers that route to them
/// in turn, reach the least for their upper part, or fall short of it for
/// their lower one. Outcome processing gives these points before the part is
/// reached, and a router that was not presented adds none. Refuses routers of
/// one part that differ in their least points or in whether it is their upper
/// part.
fn routed(sheet: &FormatSheet, part: &Part) -> Result<Option<Element>> {
    let routers = sheet.routers_to(&part.identifier).into_iter();
    let routings = routers.filter_map(|router| router.routing.as_ref());
    let mut ways = routings.map(|to| (to.at_least.get(), to.upper == part.identifier));
    let Some((at_least, upper)) = ways.next() else {
        return Ok(None);
    };
    if ways.any(|way| way != (at_least, upper)) {
        return Err(format!(
            "part {}: the routers to it differ in their least points or in whether it is their upper part",
            part.identifier
        )
        .into());
    }
    // A part routes to those that follow it, so going back from this one
    // finds each router to a router before its own.
    let mut chain = vec![part];
    for router in sheet.parts.iter().rev() {
        let leads = |to: &&Part| {
            let routers = sheet.routers_to(&to.identifier);
            routers.iter().any(|of| of.identifier == router.identifier)
        };
        if chain.iter().any(leads) {
            chain.push(router);
        }
    }
    let sections = chain[1..].iter().rev().flat_map(|router| &router.sections);
    let counted = sections.filter(|section| section.counted());
    let points = sum(counted.map(|section| variable(&section.identifier)));
    let comparison = if upper { "qti-gte" } else { "qti-lt" };
    Ok(Some(element(comparison, [points, float(at_least)])))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::package::TEST;
    use crate::test_material::{changed, cited, estimated, written_file};

    /// The test of interpretation INT-102 of the conformance suite.
    #[test]
    fn the_scores_a_candidate_reads_are_declared_first_for_candidates_with_their_labels() {
        let reported = cited(json!([
            { "score": "The level", "leftOut": "The owner gives no table." },
            { "score": "Both", "read": [
                { "outcome": "reading1", "label": "Reading & more" },
                { "outcome": "SCORE", "label": "Total" },
            ] },
        ]));
        let test = written_file(&changed(json!({ "/reported": reported })), TEST);
        let declared = test.split("<qti-outcome-declaration ").skip(1);
        let declared = declared.filter_map(|of| of.split(" cardinality").next());
        assert_eq!(
            declared.collect::<Vec<_>>(),
            [
                r#"identifier="reading1" view="candidate" interpretation="Reading &amp; more""#,
                r#"identifier="SCORE" view="candidate" interpretation="Total""#,
                r#"identifier="listening1""#,
            ]
        );
    }

    #[test]
    fn a_spoken_answer_may_arrive_late_and_a_part_that_goes_on_to_written_ones_ends_at_its_time() {
        let one = |section: &str, limit: u32, kind: &str| {
            json!({
                "identifier": section,
                "title": section,
                "questions": cited(json!({ "count": 1 })),
                "questionKinds": cited(json!([{ "interaction": kind, "responseSeconds": 45 }])),
                "questionTimeLimit": cited(json!({ "seconds": limit })),
                "scoring": cited(json!({ "markedOutOf": 5 })),
            })
        };
        let test = written_file(
            &changed(json!({
                "/parts/0/sections": [one("spoken", 45, "spokenAnswer"), one("written", 600, "extendedText")],
                "/parts/1/sections": [one("last", 60, "spokenAnswer")],
            })),
            TEST,
        );
        let limits = test.lines().map(str::trim);
        let limits = limits.filter(|line| line.starts_with("<qti-time-limits"));
        assert_eq!(
            limits.collect::<Vec<_>>(),
            [
                r#"<qti-time-limits max-time="2550"/>"#,
                r#"<qti-time-limits max-time="45" allow-late-submission="true"/>"#,
                r#"<qti-time-limits max-time="600"/>"#,
                r#"<qti-time-limits max-time="3300" allow-late-submission="true"/>"#,
                r#"<qti-time-limits max-time="60" allow-late-submission="true"/>"#,
            ]
        );
    }

    #[test]
    fn a_question_counts_for_its_marks_and_is_held_until_its_recording_and_its_answer_are_over() {
        // programmes/coverage#Answer that counts for more than its rating
        // programmes/coverage#Question held to its end
        let answer = json!({ "interaction": "spokenAnswer", "preparationSeconds": 3, "responseSeconds": 15 });
        let mut heard = answer.clone();
        heard["count"] = json!(1);
        heard["recording"] = json!(true);
        heard["silentSeconds"] = json!(45);
        heard["recordingSeconds"] = json!(18);
        let mut read = answer;
        read["count"] = json!(2);
        let section = "/parts/1/sections/0";
        let test = written_file(
            &changed(json!({
                format!("{section}/questions"): cited(json!({ "count": 3 })),
                format!("{section}/questionKinds"): cited(json!([heard, read])),
                format!("{section}/scoring"): cited(json!({ "markedOutOf": 5 })),
                format!("{section}/questionMarks"): cited(json!({ "marks": [15, 1, 2] })),
                format!("{section}/questionMinimumTime"): cited(json!({})),
            })),
            TEST,
        );
        let held = test.lines().map(str::trim);
        let held = held.skip_while(|line| !line.contains(r#"identifier="reading1-01""#));
        let held = held.filter(|line| line.contains("min-time") || line.contains("qti-weight "));
        assert_eq!(
            held.collect::<Vec<_>>(),
            [
                r#"<qti-time-limits min-time="81"/>"#,
                r#"<qti-weight identifier="WEIGHT" value="3"/>"#,
                r#"<qti-time-limits min-time="18"/>"#,
                r#"<qti-weight identifier="WEIGHT" value="0.2"/>"#,
                r#"<qti-time-limits min-time="18"/>"#,
                r#"<qti-weight identifier="WEIGHT" value="0.4"/>"#,
            ]
        );
    }

    #[test]
    fn a_candidate_sees_the_section_of_questions_in_versions_and_none_around_each() {
        let versions = estimated(json!({ "count": 2 }));
        let format = changed(json!({
            "/parts/0/sections/0/parallelForms": versions,
            "/parts/0/sections/0/title": "Listening & more",
        }));
        let test = written_file(&format, TEST);
        let shown = test
            .lines()
            .filter(|line| line.contains("visible=\"true\""));
        assert_eq!(
            shown.map(str::trim).collect::<Vec<_>>(),
            [
                r#"<qti-assessment-section identifier="listening1" title="Listening &amp; more" visible="true">"#,
                r#"<qti-assessment-section identifier="reading1" title="reading" visible="true">"#,
            ]
        );
    }
}
