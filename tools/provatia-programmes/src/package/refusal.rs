//! The format sheets the writer cannot write.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use provatia_qti::decimal;

use super::cohort_scores::scale_refusal;
use super::scores::{outcomes, thresholds};
use crate::Result;
use crate::format_sheet::{ComponentScore, FormatSheet, Positive, Routing, Scale, TotalRule};
use crate::templates::total_of_choices;

/// Refuses what the writer cannot write: a score of several sections that
/// names one that does not count, a maximum of a section that does not
/// count, a threshold, a conversion, or a decisive trait of a section without
/// a maximum, a cohort score that can leave its scale, and what the other
/// functions here refuse.
pub(super) fn refusal(sheet: &FormatSheet) -> Result<()> {
    for score in &sheet.scores {
        let counts = |named: &&String| {
            let mut sections = sheet.sections();
            sections.any(|section| section.identifier == **named && section.counted())
        };
        if let Some(section) = score.sections.iter().find(|named| !counts(named)) {
            return Err(format!(
                "score {}: no section {section} that counts",
                score.identifier
            )
            .into());
        }
    }
    for section in sheet.sections() {
        let needs_maximum = section.threshold.is_some()
            || section.conversion.is_some()
            || section.scoring.has_decisive_trait();
        let what = if section.maximum.is_some() && !section.counted() {
            "a maximum only for a section that counts"
        } else if section.maximum.is_none() && needs_maximum {
            "a threshold, a conversion, or a decisive trait only with a maximum"
        } else {
            continue;
        };
        return Err(format!("section {}: {what}", section.identifier).into());
    }
    for score in sheet.component_scores() {
        conversion_refusal(&score)?;
    }
    total_refusal(sheet)?;
    least_score_refusal(sheet)?;
    time_refusal(sheet)?;
    stages_refusal(sheet)?;
    scale_refusal(sheet)?;
    routing_refusal(sheet)
}

/// Refuses the conversion of `score` where it has no scale, and where its
/// rows do not fall from the greatest score of the scale, which the questions
/// reach, to the least, which 0 points give. The steps of a line that do not
/// divide the scale miss an end of it.
fn conversion_refusal(score: &ComponentScore<'_>) -> Result<()> {
    let Some(conversion) = score.conversion else {
        return Ok(());
    };
    let identifier = score.identifier;
    let Some(scale) = score.scale else {
        return Err(format!("{identifier}: a conversion only with a scale").into());
    };
    let most = score.maximum;
    let Scale { minimum, maximum } = **scale;
    let table = conversion.rows(most, scale);
    let falls = |rows: &[(f64, f64)]| rows[0].0 > rows[1].0 && rows[0].1 > rows[1].1;
    let first = table.first().filter(|(points, _)| *points <= most);
    if table.windows(2).all(falls)
        && first.map(|(_, score)| *score) == Some(maximum)
        && table.last() == Some(&(0.0, minimum))
    {
        return Ok(());
    }
    Err(format!(
        "{identifier}: the rows of its conversion fall from {maximum}, at {most} points or fewer, to {minimum}, at 0"
    )
    .into())
}

/// Refuses a mean of no scores named, a total of a score the test does not
/// declare or of one score twice, two forms of it that one candidate can
/// take, and one without a maximum, unless each choice of parts has another.
fn total_refusal(sheet: &FormatSheet) -> Result<()> {
    let Some(total) = &sheet.total else {
        return Ok(());
    };
    match total.maximum {
        None if !total_of_choices(sheet) => return Err("total: no maximum".into()),
        Some(maximum) if total_of_choices(sheet) => {
            return Err(format!(
                "total: a maximum of {maximum}, where each choice of parts has another"
            )
            .into());
        }
        _ => {}
    }
    let Some(forms) = &total.of else {
        return match total.rule {
            TotalRule::Sum => Ok(()),
            TotalRule::Mean => Err("total: a mean only of the scores it names".into()),
        };
    };
    let scores = sheet.component_scores();
    let mut choices = BTreeSet::new();
    for form in forms {
        let mut named = BTreeSet::new();
        for name in form {
            if scores.iter().all(|score| score.identifier != name) {
                return Err(
                    format!("total: no section with a maximum, and no score, {name}").into(),
                );
            }
            if !named.insert(name) {
                return Err(format!("total: names {name} twice").into());
            }
        }
        if !choices.insert(sheet.choices(form)) {
            return Err("total: two forms of the same chosen parts".into());
        }
    }
    Ok(())
}

/// Refuses levels of what is no number that the test declares, levels whose
/// least scores do not fall, and a least score, of a pass or of a level, that
/// nobody reaches.
fn least_score_refusal(sheet: &FormatSheet) -> Result<()> {
    let outcomes = outcomes(sheet)?;
    let numbers = outcomes.iter().filter(|of| of.base_type == "float");
    let numbers = numbers.map(|of| (of.identifier.as_str(), of.most.unwrap_or(f64::INFINITY)));
    let numbers: BTreeMap<&str, f64> = numbers.collect();
    let mut least_scores = thresholds(sheet);
    for levels in &sheet.levels {
        let mut of = levels.of.iter();
        if let Some(unknown) = of.find(|of| !numbers.contains_key(of.as_str())) {
            return Err(format!("levels: {unknown} is no score the test declares").into());
        }
        if levels.table.windows(2).any(|rows| rows[0].0 <= rows[1].0) {
            return Err(format!(
                "levels of {}: their least scores fall from row to row",
                levels.of.join(", ")
            )
            .into());
        }
        least_scores.extend(levels.of.iter().map(|of| (of.clone(), levels.table[0].0)));
    }
    for (score, least) in least_scores {
        let most = numbers[score.as_str()];
        if least > most {
            return Err(
                format!("{score}: a least score of {least}, where {most} is the greatest").into(),
            );
        }
    }
    Ok(())
}

/// Refuses a least time that ends after the limit beside it.
fn time_refusal(sheet: &FormatSheet) -> Result<()> {
    let parts = sheet.parts.iter();
    let parts = parts.map(|of| (&of.identifier, &of.minimum_time, &of.time_limit));
    let questions = sheet.sections().map(|of| {
        let (least, limit) = (&of.question_minimum_time, &of.question_time_limit);
        (&of.identifier, least, limit)
    });
    for (identifier, least, limit) in parts.chain(questions) {
        if let (Some(least), Some(limit)) = (least, limit)
            && least.seconds > limit.seconds
        {
            return Err(format!(
                "{identifier}: a least time of {} seconds, where {} is the limit",
                least.seconds, limit.seconds
            )
            .into());
        }
    }
    Ok(())
}

/// Refuses a final score across stages without a total that has a maximum,
/// and one whose percents do not add up to 100.
fn stages_refusal(sheet: &FormatSheet) -> Result<()> {
    let Some(stages) = &sheet.stages else {
        return Ok(());
    };
    let most = sheet.total.as_ref().and_then(|total| total.maximum);
    if most.is_none() {
        return Err("stages: only beside a total with a maximum".into());
    }
    let earlier = stages.earlier.iter().map(|stage| stage.percent);
    let percents = earlier.chain([stages.percent]).map(Positive::get);
    let percents = decimal::sum(&percents.collect::<Vec<_>>());
    if decimal::difference(percents, 100.0) != 0.0 {
        return Err(format!("stages: their percents come to {percents} and not to 100").into());
    }
    Ok(())
}

/// Refuses a router whose sections have no score, that routes from more
/// points than they give, or that routes to a part that does not follow it.
fn routing_refusal(sheet: &FormatSheet) -> Result<()> {
    // The most points with which a candidate leaves each router so far.
    let mut left: Vec<(&Routing, f64)> = Vec::new();
    for (place, router) in sheet.parts.iter().enumerate() {
        let Some(routing) = &router.routing else {
            continue;
        };
        let refused = |what: String| Err(format!("part {}: {what}", router.identifier).into());
        if router.sections.iter().any(|of| of.maximum.is_none()) {
            return refused(
                "routes by the scores of its sections, and one has no maximum".to_owned(),
            );
        }
        for named in iter::once(&routing.upper).chain(&routing.lower) {
            let mut later = sheet.parts[place + 1..].iter();
            if !later.any(|later| later.identifier == *named) {
                return refused(format!("routes to {named}, which does not follow it"));
            }
        }
        let sections = router.sections.iter();
        let own = sections.filter_map(|of| Some(of.maximum.as_ref()?.points));
        let before = left
            .iter()
            .filter(|(to, _)| to.leads_to(&router.identifier));
        let before = before.map(|(_, most)| *most).fold(0.0, f64::max);
        let most = decimal::sum(&own.chain([before]).collect::<Vec<_>>());
        let least = routing.at_least.get();
        if least > most {
            return refused(format!(
                "routes from {least} points on, and {most} are the most until then"
            ));
        }
        left.push((routing, most));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::test_material::{changed, cited, files_error, part};

    const KINDS: &str = "/parts/0/sections/0/questionKinds";
    const SCORING: &str = "/parts/0/sections/0/scoring";
    const MAXIMUM: &str = "/parts/0/sections/0/maximum";
    const ROUTING: &str = "/parts/0/routing";
    const LEVELS: &str = "/levels";

    /// A score of `sections`.
    fn score(identifier: &str, sections: [&str; 2]) -> Value {
        cited(json!({ "identifier": identifier, "sections": sections, "maximum": 100 }))
    }

    /// A routing to `upper` from `points` on.
    fn leads(upper: &str, points: u32) -> Value {
        cited(json!({ "atLeast": points, "upper": upper }))
    }

    /// Asserts that the format sheet with each of the changes is refused in
    /// these words.
    fn refused(sheets: impl IntoIterator<Item = (Value, &'static str)>) {
        for (changes, refused) in sheets {
            assert_eq!(files_error(&changed(changes)), refused);
        }
    }

    #[test]
    fn scores_that_the_test_cannot_give_are_refused() {
        let both = ["listening1", "reading1"];
        let decisive = json!([{ "outcome": "CONTENT", "maximum": 4, "decisive": true }]);
        let leading = |identifier: &str, points: u32| {
            let mut part = part(identifier, 3300);
            part["routing"] = leads("third", points);
            part
        };
        refused([
            (
                json!({ "/scores": [score("BOTH", ["listening1", "writing1"])] }),
                "score BOTH: no section writing1 that counts",
            ),
            (
                json!({ KINDS: cited(json!([{ "interaction": "extendedText" }])), SCORING: cited(json!({ "traits": decisive })), MAXIMUM: null }),
                "section listening1: a threshold, a conversion, or a decisive trait only with a maximum",
            ),
            (
                json!({ SCORING: cited(json!({ "counted": false })) }),
                "section listening1: a maximum only for a section that counts",
            ),
            (
                json!({ "/total/of": ["listening1", "writing1"] }),
                "total: no section with a maximum, and no score, writing1",
            ),
            (
                json!({ "/total/of": ["listening1", "listening1"] }),
                "total: names listening1 twice",
            ),
            (
                json!({ "/total/rule": "mean" }),
                "total: a mean only of the scores it names",
            ),
            (
                json!({ "/total/of": [["listening1"], ["reading1"]] }),
                "total: two forms of the same chosen parts",
            ),
            (
                json!({ LEVELS: cited(json!([{ "of": ["UNKNOWN"], "table": [[10, "A"]] }])) }),
                "levels: UNKNOWN is no score the test declares",
            ),
            (
                json!({ LEVELS: cited(json!([{ "of": ["SCORE"], "table": [[10, "B"], [20, "A"]] }])) }),
                "levels of SCORE: their least scores fall from row to row",
            ),
            (
                json!({ "/reported/0/read/0/outcome": "TOTAL" }),
                "reported: TOTAL is no test outcome",
            ),
            (
                json!({ ROUTING: leads("writing", 12) }),
                "part listening: routes to writing, which does not follow it",
            ),
            (
                json!({ ROUTING: leads("reading", 12), MAXIMUM: null }),
                "part listening: routes by the scores of its sections, and one has no maximum",
            ),
            (
                json!({ "/parts": [leading("first", 12), leading("second", 21), part("third", 3300)] }),
                "part third: the routers to it differ in their least points or in whether it is their upper part",
            ),
            (
                json!({
                    "/scores": [score("BOTH", both), score("AGAIN", both)],
                    "/cohortScore": {
                        "method": cited(json!({ "method": "irt_2pl" })),
                        "placement": cited(json!({ "mean": 500, "standardDeviation": 100 })),
                    },
                }),
                "BOTH: the ability of a score of several sections is estimated from the whole test, and is its only one",
            ),
        ]);
    }

    #[test]
    fn a_value_that_no_candidate_can_reach_is_refused() {
        // programmes/coverage#Pass mark that nobody reaches
        let stages = |percent: u32| {
            let first =
                json!({ "identifier": "FIRST", "title": "First", "maximum": 550, "percent": 40 });
            cited(json!({
                "identifier": "FINAL",
                "earlier": [first],
                "percent": percent,
                "scale": cited(json!({ "maximum": 100 })),
            }))
        };
        refused([
            (
                json!({ "/total/threshold": cited(json!({ "minimum": 101 })) }),
                "SCORE: a least score of 101, where 100 is the greatest",
            ),
            (
                json!({ LEVELS: cited(json!([{ "of": ["listening1"], "table": [[51, "A"], [0, "B"]] }])) }),
                "listening1: a least score of 51, where 50 is the greatest",
            ),
            (
                json!({ ROUTING: leads("reading", 51) }),
                "part listening: routes from 51 points on, and 50 are the most until then",
            ),
            (
                json!({ "/parts/1/minimumTime": cited(json!({ "seconds": 3301 })) }),
                "reading: a least time of 3301 seconds, where 3300 is the limit",
            ),
            (
                json!({ "/stages": stages(50) }),
                "stages: their percents come to 90 and not to 100",
            ),
            (
                json!({ "/stages": stages(60), "/total/maximum": null, "/parts/1/chosen": cited(json!({})) }),
                "stages: only beside a total with a maximum",
            ),
            // programmes/coverage#Total of chosen subjects
            (
                json!({ "/parts/1/chosen": cited(json!({})) }),
                "total: a maximum of 100, where each choice of parts has another",
            ),
            (json!({ "/total/maximum": null }), "total: no maximum"),
        ]);
    }

    /// Asserts that a section of `kinds`, scored by `scoring`, is refused with
    /// `refused`, naming its first item.
    fn assert_kinds_refused(kinds: &Value, scoring: Value, refused: &str) {
        let maximum =
            (scoring != json!({ "counted": false })).then(|| cited(json!({ "points": 50 })));
        let changes =
            json!({ KINDS: cited(kinds.clone()), SCORING: cited(scoring), MAXIMUM: maximum });
        assert_eq!(
            files_error(&changed(changes)),
            format!("listening1-01: {refused}"),
            "{kinds}"
        );
    }

    #[test]
    fn questions_that_an_item_cannot_hold_are_refused() {
        let introduction = json!({ "interaction": "spokenAnswer", "material": "introduction", "responseSeconds": 30 });
        let choice = json!({ "interaction": "choice", "choices": 4 });
        let no_question = "what is no question, such as a page of instructions, stands only in a section that holds nothing else and does not count";
        let points =
            |incorrect: i32| json!({ "correct": 1, "incorrect": incorrect, "unanswered": 0 });
        let uncounted = json!({ "counted": false });
        for (kinds, scoring, refused) in [
            (
                json!([{ "interaction": "extendedText" }]),
                points(0),
                "a marker scores a written text or a spoken answer, and nothing else",
            ),
            (
                json!([{ "interaction": "headings", "together": 5, "choices": 5 }]),
                points(0),
                "no more headings than paragraphs",
            ),
            (
                json!([{ "interaction": "wrongPart", "together": 2 }]),
                points(0),
                "an item of its kind holds one question",
            ),
            (
                json!([{ "interaction": "completeWords", "together": 10 }]),
                points(-1),
                "several questions of an item each give points for a correct answer alone",
            ),
            (
                json!([{ "interaction": "choice", "choices": 4, "answers": 2 }]),
                points(0),
                "a question of its kind has one right answer",
            ),
            (
                json!([{ "interaction": "multipleChoice", "choices": 5, "answers": 2, "together": 2 }]),
                points(0),
                "a question of several right answers is alone in its item",
            ),
            (
                json!([{ "interaction": "typedWords", "answers": 5 }]),
                points(-1),
                "several right answers each give points, and only options and words chosen take some back",
            ),
            (
                json!([{ "interaction": "wordBank", "choices": 7, "answers": 5 }]),
                points(0),
                "the writer's text has 5 right answers and 8 choices",
            ),
            (
                json!([{ "interaction": "dictation" }]),
                points(0),
                "the writer's text has 8 right answers",
            ),
            (
                json!([{ "interaction": "instructions" }]),
                points(0),
                no_question,
            ),
            (json!([introduction, choice]), uncounted, no_question),
        ] {
            assert_kinds_refused(&kinds, scoring, refused);
        }
    }

    #[test]
    fn a_number_that_a_kind_lacks_or_cannot_have_is_refused() {
        let points = json!({ "correct": 1, "incorrect": 0, "unanswered": 0 });
        let marked = json!({ "markedOutOf": 9 });
        for (kind, scoring, refused) in [
            // programmes/coverage#Task without its number
            (
                json!({ "interaction": "multipleChoice" }),
                &points,
                "`choices` are 2 to 10",
            ),
            (
                json!({ "interaction": "matching", "together": 2 }),
                &points,
                "`choices` are 2 to 10",
            ),
            (
                json!({ "interaction": "completeText" }),
                &points,
                "no limit of words",
            ),
            (
                json!({ "interaction": "spokenAnswer" }),
                &marked,
                "no seconds of its answer",
            ),
            (
                json!({ "interaction": "choice", "choices": 1 }),
                &points,
                "`choices` are 2 to 10",
            ),
            (
                json!({ "interaction": "choice", "choices": 11 }),
                &points,
                "`choices` are 2 to 10",
            ),
            (
                json!({ "interaction": "choice", "options": ["True"] }),
                &points,
                "`choices` are 2 to 10",
            ),
            (
                json!({ "interaction": "choice", "options": "figures", "choices": 5 }),
                &points,
                "`choices` are 2 to 4",
            ),
            (
                json!({ "interaction": "multipleChoice", "choices": 4, "answers": 4 }),
                &points,
                "4 right answers of 4",
            ),
            (
                json!({ "interaction": "match", "choices": 3 }),
                &points,
                "the writer writes a table of 2 columns",
            ),
        ] {
            assert_kinds_refused(&json!([kind]), scoring.clone(), refused);
        }
    }

    #[test]
    fn a_shared_passage_without_its_length_is_refused() {
        refused([(
            json!({ "/parts/0/sections/0/sharing": cited(json!([{ "questions": [50], "shares": "passage" }])) }),
            "listening1-01-passage: no length",
        )]);
    }

    #[test]
    fn a_conversion_without_a_scale_or_with_a_table_that_does_not_fall_over_it_is_refused() {
        // programmes/coverage#Table that stops below the top of its scale
        let scale = "/parts/0/sections/0/scale";
        let conversion = "/parts/0/sections/0/conversion";
        let table = |rows: Value| cited(json!({ "table": rows }));
        assert_eq!(
            files_error(&changed(json!({ conversion: table(json!([[0, 31]])) }))),
            "listening1: a conversion only with a scale"
        );
        for stated in [
            table(json!([[50, 68], [10, 50], [20, 40], [0, 31]])),
            table(json!([[50, 68], [20, 40], [10, 50], [0, 31]])),
            table(json!([[51, 68], [0, 31]])),
            table(json!([[50, 69], [0, 31]])),
            table(json!([[50, 67], [0, 31]])),
            table(json!([[50, 68], [1, 31]])),
            table(json!([[50, 68], [0, 32]])),
            cited(json!({ "roundTo": 2 })),
        ] {
            let changes = json!({
                scale: cited(json!({ "minimum": 31, "maximum": 68 })),
                conversion: stated.clone(),
            });
            assert_eq!(
                files_error(&changed(changes)),
                "listening1: the rows of its conversion fall from 68, at 50 points or fewer, to 31, at 0",
                "{stated}"
            );
        }
    }
}
