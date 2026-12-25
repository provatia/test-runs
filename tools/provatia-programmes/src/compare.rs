//! The comparison of the test of a reference simulation or of a template
//! with its format sheet: it has the sheet's parts, each with its time
//! limit, and its sections, each presenting the sheet's number of questions.

use std::collections::BTreeMap;

use provatia_qti::{
    AssessmentSection, AssessmentTest, SectionAssembly, SectionMember, TestPart, TestPartSection,
    TimeLimits,
};

use crate::Result;
use crate::format_sheet::{FormatSheet, Section};
use crate::package::versions;

/// Each way the test document `document`, at `path`, departs from `sheet`.
pub(crate) fn problems(path: &str, sheet: &FormatSheet, document: &str) -> Vec<String> {
    let test = match AssessmentTest::read(document) {
        Ok(test) => test,
        Err(error) => return vec![format!("{path}: {error}")],
    };
    let mut problems = Vec::new();
    problems.extend(time_limit_problem(
        &format!("{path}: the test"),
        test.time_limits.as_ref(),
        sheet.time_limit.as_ref().map(|limit| limit.seconds),
    ));
    for part in &sheet.parts {
        let Some(test_part) = test
            .test_parts
            .iter()
            .find(|test_part| test_part.identifier.as_str() == part.identifier)
        else {
            problems.push(format!(
                "{path}: part {}: the test has no such test part",
                part.identifier
            ));
            continue;
        };
        problems.extend(time_limit_problem(
            &format!("{path}: part {}", part.identifier),
            test_part.controls.time_limits.as_ref(),
            part.time_limit.as_ref().map(|limit| limit.seconds),
        ));
        for section in &part.sections {
            let place = format!(
                "{path}: part {}, section {}",
                part.identifier, section.identifier
            );
            let Some(found) = find(test_part, &section.identifier) else {
                problems.push(format!("{place}: the test has no such section"));
                continue;
            };
            problems.extend(time_limit_problem(
                &place,
                found.controls.time_limits.as_ref(),
                section.time_limit.as_ref().map(|limit| limit.seconds),
            ));
            let held = match questions_held(section) {
                Ok(held) => held,
                Err(error) => {
                    problems.push(format!("{place}: {error}"));
                    continue;
                }
            };
            match presented(found, &held) {
                None => problems.push(format!(
                    "{place}: the test selects sections, adapts, or refers to another document, which the comparison does not count"
                )),
                Some(count) if count != section.questions.count => problems.push(format!(
                    "{place}: the format sheet states {} questions, and the test presents {count}",
                    section.questions.count
                )),
                Some(_) => {}
            }
        }
        problems.extend(test_part.sections.iter().filter_map(|member| match member {
            TestPartSection::Section(section)
                if !part.sections.iter().any(|known| known.identifier == section.identifier.as_str()) =>
            {
                Some(format!(
                    "{path}: part {}, section {}: the format sheet has no such section",
                    part.identifier, section.identifier
                ))
            }
            TestPartSection::Section(_) => None,
            TestPartSection::SectionRef(reference) => Some(format!(
                "{path}: part {}, section {}: a section of another document, which the comparison does not read",
                part.identifier, reference.identifier
            )),
        }));
    }
    problems.extend(
        test.test_parts
            .iter()
            .filter(|test_part| {
                !sheet
                    .parts
                    .iter()
                    .any(|part| part.identifier == test_part.identifier.as_str())
            })
            .map(|test_part| {
                format!(
                    "{path}: part {}: the format sheet has no such part",
                    test_part.identifier
                )
            }),
    );
    problems
}

/// How the maximum time of `time_limits`, at `place`, departs from the
/// `seconds` of the format sheet, none where it does not.
fn time_limit_problem(
    place: &str,
    time_limits: Option<&TimeLimits>,
    seconds: Option<u32>,
) -> Option<String> {
    let max_time = time_limits
        .and_then(|limits| limits.max_time.as_ref())
        .map(|max_time| *max_time.value());
    let show = |seconds: Option<f64>| {
        seconds.map_or_else(|| "none".to_owned(), |seconds| format!("{seconds} seconds"))
    };
    (max_time != seconds.map(f64::from)).then(|| {
        format!(
            "{place}: the format sheet states a time limit of {}, and the test gives {}",
            show(seconds.map(f64::from)),
            show(max_time),
        )
    })
}

/// The section of `part` whose identifier is `identifier`.
fn find<'a>(part: &'a TestPart, identifier: &str) -> Option<&'a AssessmentSection> {
    part.sections.iter().find_map(|member| match member {
        TestPartSection::Section(section) if section.identifier.as_str() == identifier => {
            Some(&**section)
        }
        _ => None,
    })
}

/// How many questions each item of `section` holds, by its identifier.
fn questions_held(section: &Section) -> Result<BTreeMap<String, usize>> {
    let items = section.items()?;
    Ok(items
        .iter()
        .flat_map(|item| {
            let identifiers = versions(section, item);
            identifiers
                .into_iter()
                .map(|identifier| (identifier, item.questions))
        })
        .collect())
}

/// The number of questions `section` presents, of items that hold as many
/// as `held` says, and 1 where it does not; none where a selection of
/// sections or of unlike items, an adaptive engine, or another document
/// decides it.
fn presented(section: &AssessmentSection, held: &BTreeMap<String, usize>) -> Option<usize> {
    let SectionAssembly::Rules { selection, .. } = &section.assembly else {
        return None;
    };
    let questions = |item: &str| held.get(item).copied().unwrap_or(1);
    if let Some(selection) = selection {
        let each: Option<Vec<_>> = section
            .members
            .iter()
            .map(|member| match member {
                SectionMember::ItemRef(item) => Some(questions(item.identifier.as_str())),
                _ => None,
            })
            .collect();
        let each = each?;
        let first = *each.first()?;
        let select = usize::try_from(*selection.select.value()).ok()?;
        return each
            .iter()
            .all(|questions| *questions == first)
            .then_some(first * select);
    }
    section
        .members
        .iter()
        .try_fold(0, |count, member| match member {
            SectionMember::ItemRef(item) => Some(count + questions(item.identifier.as_str())),
            SectionMember::Section(inner) => Some(count + presented(inner, held)?),
            SectionMember::SectionRef(_) | SectionMember::Include(_) => None,
        })
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::package;
    use crate::test_material::{programme, written_file};

    const PATH: &str = "programmes/toefl-itp/package/test.xml";

    /// The format sheet of `format`, and the test written from it.
    fn written(format: &Value) -> (FormatSheet, String) {
        let sheet = FormatSheet::new(format).expect("the sheet is read");
        (sheet, written_file(format, package::TEST))
    }

    #[test]
    fn a_section_one_question_short_is_named_with_both_counts() {
        // programmes/coverage#One question short
        let (sheet, test) = written(&programme().format);
        let test = test.replace(
            r#"      <qti-assessment-item-ref identifier="listening1-50" href="items/listening1-50.xml"/>
"#,
            "",
        );
        assert_eq!(
            problems(PATH, &sheet, &test),
            [format!(
                "{PATH}: part listening, section listening1: the format sheet states 50 questions, and the test presents 49"
            )]
        );
    }

    #[test]
    fn a_section_that_draws_two_versions_of_a_question_is_named_with_both_counts() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["parallelForms"] =
            serde_json::json!({ "count": 2, "demands": [] });
        let (sheet, test) = written(&format);
        assert_eq!(problems(PATH, &sheet, &test), Vec::<String>::new());
        let test = test.replacen(
            r#"<qti-selection select="1"/>"#,
            r#"<qti-selection select="2"/>"#,
            1,
        );
        assert_eq!(
            problems(PATH, &sheet, &test),
            [format!(
                "{PATH}: part listening, section listening1: the format sheet states 50 questions, and the test presents 51"
            )]
        );
    }

    #[test]
    fn a_time_limit_of_half_a_minute_agrees_in_seconds() {
        // programmes/coverage#Time limit of half a minute
        let (sheet, test) = written(&programme().format);
        assert!(
            test.contains(r#"<qti-time-limits max-time="2550"/>"#),
            "{test}"
        );
        assert_eq!(problems(PATH, &sheet, &test), Vec::<String>::new());
        let test = test.replace(r#"max-time="2550""#, r#"max-time="2549.5""#);
        assert_eq!(
            problems(PATH, &sheet, &test),
            [format!(
                "{PATH}: part listening: the format sheet states a time limit of 2550 seconds, and the test gives 2549.5 seconds"
            )]
        );
    }

    #[test]
    fn parts_and_sections_on_one_side_only_are_named() {
        let (sheet, test) = written(&programme().format);
        let test = test
            .replace(r#"identifier="reading" "#, r#"identifier="writing" "#)
            .replace(r#"identifier="listening1""#, r#"identifier="listening2""#);
        assert_eq!(
            problems(PATH, &sheet, &test),
            [
                format!("{PATH}: part listening, section listening1: the test has no such section"),
                format!(
                    "{PATH}: part listening, section listening2: the format sheet has no such section"
                ),
                format!("{PATH}: part reading: the test has no such test part"),
                format!("{PATH}: part writing: the format sheet has no such part"),
            ]
        );
    }

    #[test]
    fn a_section_time_limit_that_differs_from_the_sheet_is_named() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["timeLimit"] =
            serde_json::json!({ "seconds": 600, "demands": [] });
        let (sheet, test) = written(&format);
        assert_eq!(problems(PATH, &sheet, &test), Vec::<String>::new());
        let test = test.replace(
            r#"      <qti-time-limits max-time="600"/>
"#,
            "",
        );
        assert_eq!(
            problems(PATH, &sheet, &test),
            [format!(
                "{PATH}: part listening, section listening1: the format sheet states a time limit of 600 seconds, and the test gives none"
            )]
        );
    }

    #[test]
    fn a_time_limit_of_the_test_that_differs_from_the_sheet_is_named() {
        let mut format = programme().format;
        format["timeLimit"] = serde_json::json!({ "seconds": 3600, "demands": [] });
        let (sheet, test) = written(&format);
        assert_eq!(problems(PATH, &sheet, &test), Vec::<String>::new());
        let test = test.replace(r#"max-time="3600""#, r#"max-time="3000""#);
        assert_eq!(
            problems(PATH, &sheet, &test),
            [format!(
                "{PATH}: the test: the format sheet states a time limit of 3600 seconds, and the test gives 3000 seconds"
            )]
        );
    }

    #[test]
    fn an_item_of_several_questions_counts_for_each() {
        // programmes/coverage#Items of several questions
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"] =
            serde_json::json!([{ "interaction": "completeWords", "together": 10 }]);
        let (sheet, test) = written(&format);
        assert_eq!(problems(PATH, &sheet, &test), Vec::<String>::new());
        let last = r#"      <qti-assessment-item-ref identifier="listening1-41" href="items/listening1-41.xml"/>
"#;
        let test = test.replace(last, "");
        assert_eq!(
            problems(PATH, &sheet, &test),
            [format!(
                "{PATH}: part listening, section listening1: the format sheet states 50 questions, and the test presents 40"
            )]
        );
    }
}
