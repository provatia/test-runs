//! The format sheets the writer cannot write.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use provatia_qti::decimal;

use super::cohort_scores::scale_refusal;
use super::scores::{outcomes, thresholds, weighed};
use crate::Result;
use crate::cited::Cited;
use crate::format_sheet::{
    ComponentScore, FormatSheet, Positive, Recording, Routing, Scale, Seconds, TotalRule,
};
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
        unanswered_refusal(sheet, &score)?;
    }
    total_refusal(sheet)?;
    least_score_refusal(sheet)?;
    time_refusal(sheet)?;
    recording_refusal(sheet)?;
    stages_refusal(sheet)?;
    scale_refusal(sheet)?;
    routing_refusal(sheet)
}

/// Refuses the conversion of `score` where it has no scale, where the line
/// that it draws over the scale falls or gives a number of points two scores,
/// and where its steps miss the top of the scale.
fn conversion_refusal(score: &ComponentScore<'_>) -> Result<()> {
    let Some(conversion) = score.conversion else {
        return Ok(());
    };
    let identifier = score.identifier;
    let Some((scale, line)) = score.scale.zip(score.line()) else {
        return Err(format!("{identifier}: a conversion only with a scale").into());
    };
    let Scale {
        minimum, maximum, ..
    } = **scale;
    let step = conversion.round_to.get();
    let steps = decimal::quotient(decimal::difference(maximum, minimum), step);
    let goes_on = |two: &[(f64, f64)]| two[0].0 < two[1].0 && two[0].1 <= two[1].1;
    if line.windows(2).all(goes_on) && steps.fract() == 0.0 {
        return Ok(());
    }
    Err(format!(
        "{identifier}: its conversion goes from {minimum}, at 0 points, to {maximum}, at {}, never down, in steps of {step}",
        score.maximum
    )
    .into())
}

/// Refuses the score for no answer of `score` where a question of it plays a
/// recording of its own, since `qti-number-responded` counts its plays as an
/// answer.
fn unanswered_refusal(sheet: &FormatSheet, score: &ComponentScore<'_>) -> Result<()> {
    let sections = sheet.sections();
    let sections = sections.filter(|of| score.sections.contains(&of.identifier));
    let mut kinds = sections.flat_map(|section| &section.question_kinds);
    if score.scale.is_some_and(|of| of.unanswered.is_some())
        && kinds.any(|kind| kind.recording().is_some())
    {
        return Err(format!(
            "{}: a score for no answer only where no question plays a recording of its own",
            score.identifier
        )
        .into());
    }
    Ok(())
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

/// Refuses levels of what is no number that the test declares, levels that
/// need a pass which the test does not judge, levels whose least scores do not
/// fall, and a least score, of a pass or of a level, that nobody reaches.
fn least_score_refusal(sheet: &FormatSheet) -> Result<()> {
    let outcomes = outcomes(sheet);
    let numbers = outcomes.iter().filter(|of| of.base_type == "float");
    let numbers = numbers.map(|of| (of.identifier.as_str(), of.most.unwrap_or(f64::INFINITY)));
    let numbers: BTreeMap<&str, f64> = numbers.collect();
    let mut least_scores = thresholds(sheet);
    for levels in &sheet.levels {
        let mut of = levels.of.iter();
        if let Some(unknown) = of.find(|of| !numbers.contains_key(of.as_str())) {
            return Err(format!("levels: {unknown} is no score the test declares").into());
        }
        if levels.needs_pass && !outcomes.iter().any(|of| of.identifier == "PASS") {
            return Err(format!(
                "levels of {}: they need a pass, and no score has a threshold",
                levels.of.join(", ")
            )
            .into());
        }
        let rows = levels.least_scores();
        if rows.windows(2).any(|two| two[0] <= two[1]) {
            return Err(format!(
                "levels of {}: their least scores fall from row to row",
                levels.of.join(", ")
            )
            .into());
        }
        least_scores.extend(levels.of.iter().map(|of| (of.clone(), rows[0])));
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

/// Refuses a least time of a test part that ends after the limit beside it.
fn time_refusal(sheet: &FormatSheet) -> Result<()> {
    for part in &sheet.parts {
        let times = part.minimum_time.as_ref().zip(part.time_limit.as_ref());
        if let Some((least, limit)) = times
            && least.seconds > limit.seconds
        {
            return Err(format!(
                "{}: a least time of {} seconds, where {} is the limit",
                part.identifier, least.seconds, limit.seconds
            )
            .into());
        }
    }
    Ok(())
}

/// Refuses a question, a section, or a test part whose recordings and spoken
/// answers take longer than its limit.
fn recording_refusal(sheet: &FormatSheet) -> Result<()> {
    let within = |identifier: &str, taken: u32, limit: Option<u32>| match limit {
        Some(limit) if taken > limit => Err(format!(
            "{identifier}: its recordings and spoken answers take {taken} seconds, where {limit} is the limit"
        )),
        _ => Ok(()),
    };
    let of = |limit: Option<&Cited<Seconds>>| limit.map(|limit| limit.seconds.get());
    for part in &sheet.parts {
        let mut in_part = part.recording().map_or(0, Recording::seconds);
        for section in &part.sections {
            let mut in_section = 0;
            for item in section.items()? {
                let taken = item.recording_seconds() + item.kind.speech_seconds();
                within(&section.identifier, taken, section.limit_of(&item))?;
                in_section += taken;
            }
            let limit = of(section.time_limit.as_ref());
            within(&section.identifier, in_section, limit)?;
            in_part += in_section;
        }
        within(&part.identifier, in_part, of(part.time_limit.as_ref()))?;
    }
    Ok(())
}

/// Refuses a final score across stages that weighs what is no score with a
/// maximum, whose percents do not add up to 100, or of which one candidate can
/// take two forms.
fn stages_refusal(sheet: &FormatSheet) -> Result<()> {
    let mut choices = BTreeSet::new();
    for percents in sheet.stages.iter().flat_map(|stages| &stages.percents) {
        if let Some(name) = percents.keys().find(|name| weighed(sheet, name).is_none()) {
            return Err(format!("stages: {name} is no score with a maximum").into());
        }
        let of = percents.values().copied().map(Positive::get);
        let percent = decimal::sum(&of.collect::<Vec<_>>());
        if decimal::difference(percent, 100.0) != 0.0 {
            return Err(format!("stages: their percents come to {percent} and not to 100").into());
        }
        if !choices.insert(sheet.choices(percents.keys())) {
            return Err("stages: two forms of the same chosen parts".into());
        }
    }
    Ok(())
}

/// Refuses a router of which a section that counts has no score, that routes
/// from more points than they give, or that routes to a part that does not
/// follow it.
fn routing_refusal(sheet: &FormatSheet) -> Result<()> {
    // The most points with which a candidate leaves each router so far.
    let mut left: Vec<(&Routing, f64)> = Vec::new();
    for (place, router) in sheet.parts.iter().enumerate() {
        let Some(routing) = &router.routing else {
            continue;
        };
        let refused = |what: String| Err(format!("part {}: {what}", router.identifier).into());
        let mut counted = router.sections.iter().filter(|of| of.counted());
        if counted.any(|of| of.maximum.is_none()) {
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
                json!({ LEVELS: cited(json!([{ "of": ["SCORE"], "needsPass": true, "table": [[10, "A"]] }])) }),
                "levels of SCORE: they need a pass, and no score has a threshold",
            ),
            (
                json!({ "/reported/0/read/0/outcome": "TOTAL" }),
                "reported: TOTAL is no test outcome",
            ),
            (
                json!({
                    KINDS: cited(json!([{ "interaction": "choice", "choices": 4, "recording": true }])),
                    "/parts/0/sections/0/scale": cited(json!({ "minimum": 1, "maximum": 9, "unanswered": 0 })),
                }),
                "listening1: a score for no answer only where no question plays a recording of its own",
            ),
            (
                json!({ "/needsAnswers": cited(json!({ "parts": [["listening"], ["writing"]] })) }),
                "needsAnswers: no part writing",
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
        ]);
    }

    #[test]
    fn a_value_that_no_candidate_can_reach_is_refused() {
        // programmes/coverage#Pass mark that nobody reaches
        let stages = |percents: Value| {
            cited(json!({
                "identifier": "FINAL",
                "given": [{ "identifier": "FIRST", "title": "First", "maximum": 550 }],
                "percents": percents,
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
                json!({ "/stages": stages(json!([{ "FIRST": 40, "SCORE": 50 }])) }),
                "stages: their percents come to 90 and not to 100",
            ),
            (
                json!({ "/stages": stages(json!([{ "FIRST": 40, "SECOND": 60 }])) }),
                "stages: SECOND is no score with a maximum",
            ),
            (
                json!({ "/stages": stages(json!([{ "SCORE": 100 }, { "FIRST": 40, "SCORE": 60 }])) }),
                "stages: two forms of the same chosen parts",
            ),
            // programmes/coverage#Total of chosen subjects
            (
                json!({ "/parts/1/chosen": cited(json!({})) }),
                "total: a maximum of 100, where each choice of parts has another",
            ),
            (json!({ "/total/maximum": null }), "total: no maximum"),
        ]);
    }

    #[test]
    fn recordings_and_spoken_answers_that_a_limit_does_not_hold_are_refused() {
        // programmes/coverage#Recordings longer than their part
        let limit = |seconds: u32| cited(json!({ "seconds": seconds }));
        // Of 30 seconds, heard twice, or once where the candidate starts each
        // play.
        let heard = json!({ "interaction": "choice", "choices": 4, "recording": true, "silentSeconds": 5, "recordingSeconds": 25, "plays": 2 });
        let started = |by: &str| {
            let mut kind = heard.clone();
            kind["startedBy"] = json!(by);
            kind
        };
        let spoken = json!({ "interaction": "spokenAnswer", "preparationSeconds": 15, "responseSeconds": 45 });
        refused([
            (
                json!({ "/parts/0/recording": limit(2551) }),
                "listening: its recordings and spoken answers take 2551 seconds, where 2550 is the limit",
            ),
            (
                json!({ KINDS: cited(json!([heard])) }),
                "listening: its recordings and spoken answers take 3000 seconds, where 2550 is the limit",
            ),
            (
                json!({ KINDS: cited(json!([started("candidateOnce")])) }),
                "listening: its recordings and spoken answers take 3000 seconds, where 2550 is the limit",
            ),
            (
                json!({ KINDS: cited(json!([started("candidate")])), "/parts/0/sections/0/questionTimeLimit": limit(29) }),
                "listening1: its recordings and spoken answers take 30 seconds, where 29 is the limit",
            ),
            (
                json!({
                    "/parts/0/sections/0/sharing": cited(json!([{ "questions": [20, 30], "shares": "recording", "recordingSeconds": 600 }])),
                    "/parts/0/sections/0/timeLimit": limit(1199),
                }),
                "listening1: its recordings and spoken answers take 1200 seconds, where 1199 is the limit",
            ),
            (
                json!({ KINDS: cited(json!([spoken])), SCORING: cited(json!({ "markedOutOf": 1 })), "/parts/0/timeLimit": limit(2999) }),
                "listening: its recordings and spoken answers take 3000 seconds, where 2999 is the limit",
            ),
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
                json!([{ "interaction": "matchingGaps", "together": 5, "choices": 5 }]),
                points(0),
                "no more entries to move than gaps",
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
                "5 right answers have 8 choices",
            ),
            (
                json!([{ "interaction": "dictation" }]),
                points(0),
                "the writer's text has from 8 to 8 right answers",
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
                json!({ "interaction": "choice", "options": ["True", "False", "Partly", "Not given"] }),
                &points,
                "`choices` are 2 to 3",
            ),
            (
                json!({ "interaction": "choice", "options": "figures", "choices": 6 }),
                &points,
                "`choices` are 2 to 5",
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
    fn a_conversion_without_a_scale_or_with_a_line_that_falls_or_misses_its_top_is_refused() {
        // programmes/coverage#Steps that miss the top of the scale
        let scale = "/parts/0/sections/0/scale";
        let conversion = "/parts/0/sections/0/conversion";
        let line =
            |step: u32, through: Value| cited(json!({ "roundTo": step, "through": through }));
        assert_eq!(
            files_error(&changed(json!({ conversion: line(1, json!([])) }))),
            "listening1: a conversion only with a scale"
        );
        for (step, through) in [
            (2, json!([])),
            (1, json!([[20, 40], [10, 50]])),
            (1, json!([[10, 50], [20, 40]])),
            (1, json!([[0, 40]])),
            (1, json!([[50, 60]])),
        ] {
            let changes = json!({
                scale: cited(json!({ "minimum": 31, "maximum": 68 })),
                conversion: line(step, through.clone()),
            });
            assert_eq!(
                files_error(&changed(changes)),
                format!(
                    "listening1: its conversion goes from 31, at 0 points, to 68, at 50, never down, in steps of {step}"
                ),
                "{through}"
            );
        }
    }
}
