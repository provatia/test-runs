//! The test of the reference simulation: its declarations, its parts, and
//! when each part is presented.

use quick_xml::escape::escape;

use super::cohort_scores::{COHORT, cohort_units};
use super::refusal::refusal;
use super::scores::{
    Converted, LEVEL, STAGE, Scored, WEIGHT, outcome_processing, thresholds, untaken,
};
use super::{SCHEMA, document, item_identifier, versions};
use crate::Result;
use crate::format_sheet::{
    CandidateScore, FormatSheet, Navigation, NavigationMode, Part, QuestionKind, Seconds, Section,
    Weights,
};
use crate::layout::Item;

/// The test of `sheet`: its parts, as [`test_part`] writes them; a score
/// for each section with a maximum, named by its identifier, one for each
/// of the sheet's scores of several sections, and, for a section or a score
/// with a conversion, its score on the scale, named by its identifier and
/// `_SCALED`; the total, `SCORE`, by the sheet's rule; and, where there are
/// thresholds, `PASS`, true when each score reaches its own.
pub(crate) fn test(name: &str, sheet: &FormatSheet) -> Result<String> {
    let sections: Vec<&Section> = sheet.parts.iter().flat_map(|part| &part.sections).collect();
    refusal(sheet, &sections)?;
    let converted: Vec<Converted<'_>> = sections
        .iter()
        .filter_map(|section| {
            Some(Converted {
                identifier: &section.identifier,
                scale: section.scale.as_ref()?,
                conversion: section.conversion.as_ref()?,
            })
        })
        .chain(sheet.scores.iter().filter_map(|score| {
            Some(Converted {
                identifier: &score.identifier,
                scale: score.scale.as_ref()?,
                conversion: score.conversion.as_ref()?,
            })
        }))
        .collect();
    let maxima: Vec<(&str, f64)> = sections
        .iter()
        .filter_map(|section| {
            Some((
                section.identifier.as_str(),
                section.maximum.as_ref()?.points,
            ))
        })
        .collect();
    let counted: Vec<&str> = sections
        .iter()
        .filter(|section| section.counted())
        .map(|section| section.identifier.as_str())
        .collect();
    let thresholds = thresholds(sheet, &sections);
    let untaken = untaken(sheet, &maxima, &converted, &counted);
    let mut lines = vec![
        r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_owned(),
        format!("<qti-assessment-test {SCHEMA}"),
        format!(
            r#"    identifier="{name}" title="{}">"#,
            escape(&sheet.programme)
        ),
    ];
    lines.extend(read_by_candidates(
        declarations(sheet, &maxima, &converted, !thresholds.is_empty())?,
        sheet.reported.iter().flat_map(|reported| &reported.read),
    )?);
    let limits = time_limits(None, sheet.time_limit.as_ref(), false);
    lines.extend(limits.map(|limits| format!("  {limits}")));
    for part in &sheet.parts {
        lines.extend(test_part(part, routed(sheet, part)?)?);
    }
    lines.extend(outcome_processing(
        &Scored {
            sections: &sections,
            counted: &counted,
            scores: &sheet.scores,
            converted: &converted,
            untaken: &untaken,
        },
        sheet.total.as_ref(),
        &thresholds,
        &sheet.levels,
        sheet.stages.as_ref(),
    )?);
    lines.push("</qti-assessment-test>".to_owned());
    Ok(document(&lines))
}

/// The declarations of a test of `sheet`: its context variables, and its
/// outcomes, those of the sections of `maxima` and of the scores
/// `converted` among them, and `PASS` where it `passes`.
pub(super) fn declarations(
    sheet: &FormatSheet,
    maxima: &[(&str, f64)],
    converted: &[Converted<'_>],
    passes: bool,
) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    if sheet.parts.iter().any(|part| part.chosen.is_some()) {
        lines.push(format!(
            r#"  <qti-context-declaration identifier="{CHOSEN}" cardinality="multiple" base-type="identifier"/>"#
        ));
    }
    lines.extend(sheet.stages.iter().flat_map(|stages| &stages.earlier).map(|stage| {
        format!(
            r#"  <qti-context-declaration identifier="{}" cardinality="single" base-type="float"/>"#,
            stage.identifier
        )
    }));
    lines.extend(sheet.total.iter().map(|total| {
        format!(
            r#"  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{}"/>"#,
            total.maximum
        )
    }));
    lines.extend(maxima.iter().map(|(identifier, maximum)| {
        format!(
            r#"  <qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float" normal-maximum="{maximum}"/>"#
        )
    }));
    lines.extend(sheet.scores.iter().map(|score| {
        format!(
            r#"  <qti-outcome-declaration identifier="{}" cardinality="single" base-type="float" normal-maximum="{}"/>"#,
            score.identifier, score.maximum
        )
    }));
    lines.extend(converted.iter().flat_map(Converted::declaration));
    for (levels, score) in sheet
        .levels
        .iter()
        .flat_map(|levels| levels.of.iter().map(move |score| (levels, score)))
    {
        let below = levels.below.as_ref().map_or_else(String::new, |below| {
            format!(r#" default-value="{}""#, escape(below))
        });
        lines.extend([
            format!(
                r#"  <qti-outcome-declaration identifier="{score}{LEVEL}" cardinality="single" base-type="string">"#
            ),
            format!("    <qti-interpolation-table{below}>"),
        ]);
        lines.extend(levels.table.iter().map(|(least, level)| {
            format!(
                r#"      <qti-interpolation-table-entry source-value="{least}" target-value="{}"/>"#,
                escape(level)
            )
        }));
        lines.extend([
            "    </qti-interpolation-table>".to_owned(),
            "  </qti-outcome-declaration>".to_owned(),
        ]);
    }
    if let Some(stages) = &sheet.stages {
        lines.push(format!(
            r#"  <qti-outcome-declaration identifier="{}" cardinality="single" base-type="float" normal-maximum="{}"/>"#,
            stages.identifier, stages.scale.maximum
        ));
        lines.extend(stages.earlier.iter().map(|stage| {
            format!(
                r#"  <qti-outcome-declaration identifier="{}{STAGE}" cardinality="single" base-type="float" normal-maximum="{}"/>"#,
                stage.identifier, stage.maximum
            )
        }));
    }
    lines.extend(cohort_units(sheet)?.into_iter().map(|unit| {
        format!(
            r#"  <qti-outcome-declaration identifier="{}{COHORT}" cardinality="single" base-type="float" external-scored="externalMachine"/>"#,
            unit.identifier
        )
    }));
    if passes {
        lines.push(r#"  <qti-outcome-declaration identifier="PASS" cardinality="single" base-type="boolean"/>"#.to_owned());
    }
    Ok(lines)
}

/// `declarations`, each outcome a candidate reads, as `scores` names them,
/// declared for the view `candidate` with its label as its
/// `interpretation`, and first among the outcomes in the order `scores`
/// gives, which candidates read them in (interpretation INT-102 of the
/// conformance suite).
///
/// # Errors
///
/// Fails where `scores` names an outcome the declarations hold not.
fn read_by_candidates<'s>(
    declarations: Vec<String>,
    scores: impl Iterator<Item = &'s CandidateScore>,
) -> Result<Vec<String>> {
    // Each declaration, from its first line to the next one's.
    let mut declared: Vec<Vec<String>> = Vec::new();
    for line in declarations {
        match declared.last_mut() {
            Some(lines) if !line.starts_with("  <qti-") => lines.push(line),
            _ => declared.push(vec![line]),
        }
    }
    let of = |outcome: &str| format!(r#"  <qti-outcome-declaration identifier="{outcome}" "#);
    let mut read = Vec::new();
    for CandidateScore { outcome, label } in scores {
        let place = declared
            .iter()
            .position(|lines| lines[0].starts_with(&of(outcome)))
            .ok_or_else(|| format!("reported: {outcome} is no test outcome"))?;
        let mut lines = declared.remove(place);
        let named = format!(r#"identifier="{outcome}" "#);
        lines[0] = lines[0].replacen(
            &named,
            &format!(
                r#"{named}view="candidate" interpretation="{}" "#,
                escape(label)
            ),
            1,
        );
        read.push(lines);
    }
    let first_outcome = declared
        .iter()
        .position(|lines| lines[0].starts_with("  <qti-outcome-declaration "))
        .unwrap_or(declared.len());
    declared.splice(first_outcome..first_outcome, read);
    Ok(declared.into_iter().flatten().collect())
}

/// The test part of `part`: nonlinear unless the sheet says linear, and
/// submitted together, showing the feedback of its items after the test,
/// presented only where the candidate chose it if it is `chosen` and where
/// its router's points lead to it if it is `routed`, with its least time and
/// its time limit, and its sections, each with its own where the sheet gives one.
fn test_part(part: &Part, routed: Option<Routed<'_>>) -> Result<Vec<String>> {
    let navigation = match part.navigation {
        Some(Navigation {
            mode: NavigationMode::Linear,
        }) => "linear",
        None => "nonlinear",
    };
    let mut lines = vec![format!(
        r#"  <qti-test-part identifier="{}" title="{}" navigation-mode="{navigation}" submission-mode="simultaneous">"#,
        part.identifier,
        escape(&part.title)
    )];
    if let Some(routed) = routed {
        lines.extend(routed.precondition());
    }
    if part.chosen.is_some() {
        lines.push("    <qti-pre-condition>".to_owned());
        lines.extend(chosen(&part.identifier).map(|line| format!("      {line}")));
        lines.push("    </qti-pre-condition>".to_owned());
    }
    // Feedback shows after the test, in a part that submits together
    // (QTI 3.0.1 information model, sections 2.8.2 and 7.19.2), so the
    // review gives each explanation and the attempt none. The examination
    // says whether, and from when, its candidates read the solutions.
    lines.push(
        r#"    <qti-item-session-control show-feedback="true" show-solution="true"/>"#.to_owned(),
    );
    // A part that goes on to written answers after its spoken ones ends on
    // the second, and at its time.
    let late = part.sections.last().is_some_and(is_spoken);
    let limits = time_limits(part.minimum_time.as_ref(), part.time_limit.as_ref(), late);
    lines.extend(limits.map(|limits| format!("    {limits}")));
    for section in &part.sections {
        lines.push(format!(
            r#"    <qti-assessment-section identifier="{}" title="{}" visible="true">"#,
            section.identifier,
            escape(&section.title)
        ));
        let limits = time_limits(None, section.time_limit.as_ref(), is_spoken(section));
        lines.extend(limits.map(|limits| format!("      {limits}")));
        if section.shuffled.is_some() {
            lines.push(r#"      <qti-ordering shuffle="true"/>"#.to_owned());
        }
        for item in section.items()? {
            let references = question_references(section, &item);
            // A section the candidate does not see draws one version of the
            // question (QTI 3.0.1 information model, section 5.129), so that
            // each form keeps the kind of question at each place.
            if section.parallel_forms.is_some() {
                lines.push(format!(
                    r#"      <qti-assessment-section identifier="{}" title="{}" visible="false">"#,
                    item_identifier(section, item.first),
                    escape(&section.title)
                ));
                lines.push(r#"        <qti-selection select="1"/>"#.to_owned());
                lines.extend(references.iter().map(|line| format!("        {line}")));
                lines.push("      </qti-assessment-section>".to_owned());
            } else {
                lines.extend(references.iter().map(|line| format!("      {line}")));
            }
        }
        lines.push("    </qti-assessment-section>".to_owned());
    }
    lines.push("  </qti-test-part>".to_owned());
    Ok(lines)
}

/// The references of the versions of the item at one place of `section`,
/// each with its time limits and its weight.
fn question_references(section: &Section, item: &Item<'_>) -> Vec<String> {
    let mut references = Vec::new();
    for identifier in versions(section, item) {
        let reference = format!(
            r#"<qti-assessment-item-ref identifier="{identifier}" href="items/{identifier}.xml""#
        );
        let limits = time_limits(
            section.question_minimum_time.as_ref(),
            section.question_time_limit.as_ref(),
            item.kind.is_spoken(),
        );
        let mut inside: Vec<_> = limits
            .map(|limits| format!("  {limits}"))
            .into_iter()
            .collect();
        if let Some(Weights { weights }) = &section.question_weights {
            inside.push(format!(
                r#"  <qti-weight identifier="{WEIGHT}" value="{}"/>"#,
                weights[item.first % weights.len()]
            ));
        }
        if inside.is_empty() {
            references.push(format!("{reference}/>"));
        } else {
            references.push(format!("{reference}>"));
            references.extend(inside);
            references.push("</qti-assessment-item-ref>".to_owned());
        }
    }
    references
}

/// Whether a question of `section` is answered by speaking.
fn is_spoken(section: &Section) -> bool {
    section.question_kinds.iter().any(QuestionKind::is_spoken)
}

/// The `least` time and the time `limit`, none where there is neither. A
/// submission after the limit still meets it where `late`: a recording that
/// the limit ends is sent after it.
fn time_limits(least: Option<&Seconds>, limit: Option<&Seconds>, late: bool) -> Option<String> {
    let late = if late {
        r#" allow-late-submission="true""#
    } else {
        ""
    };
    let least = least.map(|least| format!(r#" min-time="{}""#, least.seconds));
    let limit = limit.map(|limit| format!(r#" max-time="{}"{late}"#, limit.seconds));
    let times: String = least.into_iter().chain(limit).collect();
    (!times.is_empty()).then(|| format!("<qti-time-limits{times}/>"))
}

/// The context variable that names the parts a candidate chose, by their
/// identifiers.
pub(crate) const CHOSEN: &str = "CHOSEN_PARTS";

/// Whether the candidate chose the part `part`: true or false, and never
/// NULL, since a precondition skips its part only where it is false and the
/// context variable of a candidate who chose nothing is NULL.
pub(super) fn chosen(part: &str) -> impl Iterator<Item = String> {
    [
        "<qti-and>".to_owned(),
        "  <qti-not>".to_owned(),
        "    <qti-is-null>".to_owned(),
        format!(r#"      <qti-variable identifier="{CHOSEN}"/>"#),
        "    </qti-is-null>".to_owned(),
        "  </qti-not>".to_owned(),
        "  <qti-member>".to_owned(),
        format!(r#"    <qti-base-value base-type="identifier">{part}</qti-base-value>"#),
        format!(r#"    <qti-variable identifier="{CHOSEN}"/>"#),
        "  </qti-member>".to_owned(),
        "</qti-and>".to_owned(),
    ]
    .into_iter()
}

/// A part that a router part's points choose: the router's sections, the
/// least points of its upper part, and whether it is that upper part.
struct Routed<'a> {
    pub(super) sections: Vec<&'a str>,
    pub(super) at_least: f64,
    pub(super) upper: bool,
}

impl Routed<'_> {
    /// The precondition of the part: the router's points reach the least
    /// for the upper part, and fall short of it for the lower.
    pub(super) fn precondition(&self) -> Vec<String> {
        let comparison = if self.upper { "qti-gte" } else { "qti-lt" };
        let mut lines = vec![
            "    <qti-pre-condition>".to_owned(),
            format!("      <{comparison}>"),
            "        <qti-sum>".to_owned(),
        ];
        lines.extend(
            self.sections
                .iter()
                .map(|section| format!(r#"          <qti-variable identifier="{section}"/>"#)),
        );
        lines.extend([
            "        </qti-sum>".to_owned(),
            format!(
                r#"        <qti-base-value base-type="float">{}</qti-base-value>"#,
                self.at_least
            ),
            format!("      </{comparison}>"),
            "    </qti-pre-condition>".to_owned(),
        ]);
        lines
    }
}

/// How the router parts of `sheet` route to `part`, if one does: by the
/// points of their sections and of those of the routers that route to
/// them in turn, which outcome processing gives before the part is
/// reached, since a router that was not presented adds none. Refuses
/// routers of one part that differ in their least points or in whether it
/// is their upper part.
fn routed<'a>(sheet: &'a FormatSheet, part: &Part) -> Result<Option<Routed<'a>>> {
    let mut ways = routers_to(sheet, &part.identifier)
        .into_iter()
        .filter_map(|router| {
            let routing = router.routing.as_ref()?;
            Some((routing.at_least, routing.upper == part.identifier))
        });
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
    // The routers to the part, and those to them in turn, in the order of
    // the test.
    let mut chain: Vec<&Part> = Vec::new();
    let mut named = vec![part.identifier.as_str()];
    while let Some(identifier) = named.pop() {
        for router in routers_to(sheet, identifier) {
            if !chain
                .iter()
                .any(|known| known.identifier == router.identifier)
            {
                chain.push(router);
                named.push(&router.identifier);
            }
        }
    }
    chain.sort_by_key(|router| {
        sheet
            .parts
            .iter()
            .position(|part| part.identifier == router.identifier)
    });
    Ok(Some(Routed {
        sections: chain
            .iter()
            .flat_map(|router| &router.sections)
            .map(|section| section.identifier.as_str())
            .collect(),
        at_least,
        upper,
    }))
}

/// The router parts of `sheet` that route to the part `part`.
fn routers_to<'a>(sheet: &'a FormatSheet, part: &str) -> Vec<&'a Part> {
    sheet
        .parts
        .iter()
        .filter(|router| {
            router.routing.as_ref().is_some_and(|routing| {
                routing.upper == part || routing.lower.as_deref() == Some(part)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::media::RECORDING_MODULE;
    use crate::package::{TEST, files};
    use crate::test_material::{files_error, programme, written_file};
    use serde_json::Value;

    /// The test of interpretation INT-102 of the conformance suite.
    #[test]
    fn the_scores_a_candidate_reads_are_declared_first_for_candidates_with_their_labels() {
        let mut format = programme().format;
        format["reported"] = serde_json::json!([
            { "read": [{ "outcome": "SCORE", "label": "Total" }] },
            { "leftOut": "The owner gives no table." },
            { "read": [{ "outcome": "listening1", "label": "Listening & more" }] },
        ]);
        let test = written_file(&format, TEST);
        for declared in [
            r#"<qti-outcome-declaration identifier="SCORE" view="candidate" interpretation="Total" "#,
            r#"<qti-outcome-declaration identifier="listening1" view="candidate" interpretation="Listening &amp; more" "#,
        ] {
            assert!(test.contains(declared), "{test}");
        }
        let read =
            |outcome: &str| test.find(&format!(r#"identifier="{outcome}" view="candidate""#));
        assert!(read("SCORE") < read("listening1"), "{test}");
        format["reported"] = serde_json::json!([{ "read": [
            { "outcome": "listening1", "label": "Listening" },
            { "outcome": "SCORE", "label": "Total" },
        ] }]);
        let reordered = written_file(&format, TEST);
        let read =
            |outcome: &str| reordered.find(&format!(r#"identifier="{outcome}" view="candidate""#));
        assert!(read("listening1") < read("SCORE"), "{reordered}");
        format["reported"][0]["read"][1]["outcome"] = serde_json::json!("TOTAL");
        assert_eq!(files_error(&format), "reported: TOTAL is no test outcome");
    }

    /// programmes/coverage#Items of several questions
    #[test]
    fn a_section_of_items_of_ten_questions_has_a_tenth_as_many_items() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"] =
            serde_json::json!([{ "interaction": "completeWords", "together": 10 }]);
        let files = files("toefl-itp", &FormatSheet::new(&format).expect("the sheet"));
        let files = files.expect("the package is written");
        let text = |path: &str| String::from_utf8(files[path].clone()).expect("text");
        let item = r#"<qti-assessment-item-ref identifier="listening1-"#;
        assert_eq!(text(TEST).matches(item).count(), 5);
        for first in ["01", "11", "21", "31", "41"] {
            let item = text(&format!("items/listening1-{first}.xml"));
            assert!(item.contains(r#" data-questions="10""#), "{item}");
        }
    }

    #[test]
    fn a_router_part_leads_by_its_points_to_the_upper_or_the_lower_part() {
        let mut format = programme().format;
        let lower = format["parts"][1].clone();
        let mut upper = lower.clone();
        upper["identifier"] = serde_json::json!("upper");
        upper["sections"][0]["identifier"] = serde_json::json!("upper1");
        format["parts"]
            .as_array_mut()
            .expect("an array")
            .push(upper);
        format["parts"][0]["routing"] = serde_json::json!({
            "atLeast": 12,
            "upper": "upper",
            "lower": "reading",
            "demands": [],
        });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-test-part identifier="reading" title="reading" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-pre-condition>
      <qti-lt>
        <qti-sum>
          <qti-variable identifier="listening1"/>
        </qti-sum>
        <qti-base-value base-type="float">12</qti-base-value>
      </qti-lt>
    </qti-pre-condition>"#
            ) && test.contains(
                r#"  <qti-test-part identifier="upper" title="reading" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-pre-condition>
      <qti-gte>"#
            ),
            "{test}"
        );
        format["parts"][0]["routing"]["upper"] = serde_json::json!("writing");
        assert_eq!(
            files_error(&format),
            "part listening: routes to writing, which does not follow it"
        );
        format["parts"][0]["routing"]["upper"] = serde_json::json!("upper");
        format["parts"][0]["sections"][0]
            .as_object_mut()
            .expect("an object")
            .remove("maximum");
        assert_eq!(
            files_error(&format),
            "part listening: routes by the scores of its sections, and one has no maximum"
        );
    }

    #[test]
    fn a_router_part_without_a_lower_part_leads_past_its_upper_one() {
        let mut format = programme().format;
        format["parts"][0]["routing"] = serde_json::json!({
            "atLeast": 12,
            "upper": "reading",
            "demands": [],
        });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-test-part identifier="reading" title="reading" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-pre-condition>
      <qti-gte>"#
            ) && !test.contains("<qti-lt>"),
            "{test}"
        );
    }

    #[test]
    fn a_part_routed_by_two_routers_is_reached_by_the_points_of_the_chain_before_it() {
        let mut format = programme().format;
        let part = |identifier: &str| {
            let mut part = format["parts"][0].clone();
            part["identifier"] = serde_json::json!(identifier);
            part["sections"][0]["identifier"] = serde_json::json!(format!("{identifier}1"));
            part
        };
        let route = |mut router: Value, upper: &str, lower: &str, at_least: f64| {
            router["routing"] = serde_json::json!({
                "atLeast": at_least, "upper": upper, "lower": lower, "demands": [],
            });
            router
        };
        let parts = serde_json::json!([
            route(part("first"), "secondUpper", "secondLower", 10.0),
            route(part("secondLower"), "thirdUpper", "thirdLower", 20.0),
            route(part("secondUpper"), "thirdUpper", "thirdLower", 20.0),
            part("thirdLower"),
            part("thirdUpper"),
        ]);
        format["parts"] = parts;
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-test-part identifier="thirdUpper" title="listening" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-pre-condition>
      <qti-gte>
        <qti-sum>
          <qti-variable identifier="first1"/>
          <qti-variable identifier="secondLower1"/>
          <qti-variable identifier="secondUpper1"/>
        </qti-sum>
        <qti-base-value base-type="float">20</qti-base-value>"#
            ),
            "{test}"
        );
        format["parts"][2]["routing"]["atLeast"] = serde_json::json!(21);
        assert!(files_error(&format).contains("the routers to it differ"));
    }

    #[test]
    fn a_linear_part_times_each_question_and_lets_a_spoken_answer_arrive_late() {
        let mut format = programme().format;
        let part = &mut format["parts"][0];
        part["navigation"] = serde_json::json!({ "mode": "linear", "demands": [] });
        let section = &mut part["sections"][0];
        section["questions"]["count"] = serde_json::json!(2);
        section["questionTimeLimit"] = serde_json::json!({ "seconds": 45, "demands": [] });
        section["questionKinds"] = serde_json::json!([{
            "interaction": "spokenAnswer",
            "preparationSeconds": 0,
            "responseSeconds": 45,
            "demands": [],
        }]);
        section["scoring"] = serde_json::json!({ "markedOutOf": 5, "demands": [] });
        section
            .as_object_mut()
            .expect("an object")
            .remove("maximum");
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-test-part identifier="listening" title="listening" navigation-mode="linear" submission-mode="simultaneous">
    <qti-item-session-control show-feedback="true" show-solution="true"/>
    <qti-time-limits max-time="2550" allow-late-submission="true"/>"#
            ) && test.contains(
                r#"      <qti-assessment-item-ref identifier="listening1-01" href="items/listening1-01.xml">
        <qti-time-limits max-time="45" allow-late-submission="true"/>
      </qti-assessment-item-ref>"#
            ) && test.contains(r#"    <qti-time-limits max-time="3300"/>"#),
            "{test}"
        );
        let spoken = written_file(&format, "items/listening1-01.xml");
        assert!(
            spoken.contains(
                r#"  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="5"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="urn:provatia:interaction:recording" data-preparation-seconds="0" data-response-seconds="45">"#
            ) && spoken.contains(
                r#"        <qti-interaction-module id="recording" primary-path="modules/recording"/>"#
            ),
            "{spoken}"
        );
        let files = files(
            "toefl-itp",
            &FormatSheet::new(&format).expect("the sheet is read"),
        )
        .expect("the package is written");
        assert!(
            String::from_utf8(files[RECORDING_MODULE].clone())
                .expect("text")
                .contains(r#"var typeIdentifier = "urn:provatia:interaction:recording";"#)
        );
        format["parts"][0]["sections"][0]["scoring"] =
            serde_json::json!({ "correct": 1, "incorrect": 0, "unanswered": 0, "demands": [] });
        assert_eq!(
            files_error(&format),
            "listening1-01: a marker scores a written text or a spoken answer, and nothing else"
        );
    }

    #[test]
    fn a_part_that_goes_on_to_written_answers_ends_at_its_time() {
        let mut format = programme().format;
        let part = &mut format["parts"][0];
        let mut written = part["sections"][0].clone();
        written["identifier"] = serde_json::json!("writing");
        written["questionTimeLimit"] = serde_json::json!({ "seconds": 600 });
        let spoken = &mut part["sections"][0];
        spoken["questionTimeLimit"] = serde_json::json!({ "seconds": 45 });
        spoken["questionKinds"] =
            serde_json::json!([{ "interaction": "spokenAnswer", "responseSeconds": 45 }]);
        spoken["scoring"] = serde_json::json!({ "markedOutOf": 5 });
        part["sections"]
            .as_array_mut()
            .expect("the sections")
            .push(written);
        let test = written_file(&format, TEST);
        for limit in [
            r#"    <qti-time-limits max-time="2550"/>"#,
            r#"        <qti-time-limits max-time="600"/>"#,
            r#"        <qti-time-limits max-time="45" allow-late-submission="true"/>"#,
        ] {
            assert!(test.contains(limit), "{limit}: {test}");
        }
    }

    #[test]
    fn a_test_whose_parts_share_one_time_limit_has_it_and_its_parts_none() {
        let mut format = programme().format;
        format["timeLimit"] = serde_json::json!({ "seconds": 3600, "demands": [] });
        for part in 0..2 {
            format["parts"][part]
                .as_object_mut()
                .expect("a part")
                .remove("timeLimit");
        }
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-outcome-declaration identifier="reading1" cardinality="single" base-type="float" normal-maximum="50"/>
  <qti-time-limits max-time="3600"/>
  <qti-test-part"#
            ) && test.matches("qti-time-limits").count() == 1,
            "{test}"
        );
    }

    #[test]
    fn a_part_has_its_least_time_beside_its_time_limit_or_alone() {
        let mut format = programme().format;
        for part in 0..2 {
            format["parts"][part]["minimumTime"] =
                serde_json::json!({ "seconds": 300, "demands": [] });
        }
        format["parts"][1]
            .as_object_mut()
            .expect("a part")
            .remove("timeLimit");
        let test = written_file(&format, TEST);
        assert!(
            test.contains(r#"    <qti-time-limits min-time="300" max-time="2550"/>"#)
                && test.contains(r#"    <qti-time-limits min-time="300"/>"#),
            "{test}"
        );
    }

    #[test]
    fn a_shuffled_section_gives_each_candidate_its_questions_in_another_order() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["shuffled"] = serde_json::json!({ "demands": [] });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"    <qti-assessment-section identifier="listening1" title="listening" visible="true">
      <qti-ordering shuffle="true"/>
      <qti-assessment-item-ref identifier="listening1-01""#
            ) && test.matches("qti-ordering").count() == 1,
            "{test}"
        );
    }

    #[test]
    fn a_part_a_candidate_chooses_is_presented_only_where_the_context_names_it() {
        let mut format = programme().format;
        format["parts"][1]["chosen"] = serde_json::json!({ "demands": [] });
        let test = written_file(&format, TEST);
        assert!(
            test.contains(
                r#"  <qti-context-declaration identifier="CHOSEN_PARTS" cardinality="multiple" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE""#
            ) && test.contains(
                r#"  <qti-test-part identifier="reading" title="reading" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-pre-condition>
      <qti-and>
        <qti-not>
          <qti-is-null>
            <qti-variable identifier="CHOSEN_PARTS"/>
          </qti-is-null>
        </qti-not>
        <qti-member>
          <qti-base-value base-type="identifier">reading</qti-base-value>
          <qti-variable identifier="CHOSEN_PARTS"/>
        </qti-member>
      </qti-and>
    </qti-pre-condition>
    <qti-item-session-control show-feedback="true" show-solution="true"/>
    <qti-time-limits max-time="3300"/>"#
            ) && test.matches("qti-pre-condition>").count() == 2,
            "{test}"
        );
    }
}
