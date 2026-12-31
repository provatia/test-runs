//! The outcomes of the test, and the outcome processing that computes them:
//! the score of each section and of several together, each on its scale, the
//! total, the pass, the final score across stages, and the levels.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::iter;

use provatia_qti::decimal;
use quick_xml::escape::escape;

use super::cohort_scores::{COHORT, cohort_units};
use super::element::{Element, element, empty};
use super::item::responses;
use super::processing::{float, is_null, set, sum, variable};
use super::test_document::{CHOSEN, is_chosen};
use super::{item_identifiers, versions};
use crate::Result;
use crate::format_sheet::{
    ComponentScore, FormatSheet, Levels, NeedsAnswers, Positive, Scale, Section, Stages, Table,
    Total, TotalRule, Trait,
};
use crate::maxima::by_its_rule;

/// What ends the identifier of a score on its scale.
pub(crate) const SCALED: &str = "_SCALED";

/// The identifier of the weight of a question in its section's points.
pub(super) const WEIGHT: &str = "WEIGHT";

/// An outcome of the test.
pub(super) struct Outcome {
    pub(super) identifier: String,
    pub(super) base_type: &'static str,
    /// Its name for whoever gives it, where it comes from outside the test.
    title: Option<String>,
    /// Whether it comes from outside the test.
    is_given: bool,
    /// Its least and its greatest value, where it has one.
    least: Option<f64>,
    pub(super) most: Option<f64>,
    /// The table that gives its value for that of a score.
    table: Option<Element>,
}

impl Outcome {
    /// The value `identifier` of the base type `base_type`.
    fn new(identifier: impl Into<String>, base_type: &'static str) -> Self {
        Self {
            identifier: identifier.into(),
            base_type,
            title: None,
            is_given: false,
            least: None,
            most: None,
            table: None,
        }
    }

    /// The number `identifier`, which is `most` at most, where it has one.
    fn number(identifier: impl Into<String>, most: Option<f64>) -> Self {
        Self {
            most,
            ..Self::new(identifier, "float")
        }
    }

    /// The number `identifier` on `scale`, where it has one.
    fn on(scale: Option<&Scale>, identifier: impl Into<String>) -> Self {
        Self {
            least: scale.map(Scale::least),
            ..Self::number(identifier, scale.map(|scale| scale.maximum))
        }
    }

    /// The score `score` on its scale, where a conversion places it there.
    fn scaled(score: &ComponentScore<'_>) -> Option<Self> {
        let scale = score.scale?;
        Some(Self {
            table: Some(table(score.rows()?)),
            ..Self::on(Some(scale), format!("{}{SCALED}", score.identifier))
        })
    }

    /// What the score `of` gives by the table of `levels`.
    fn level(of: &str, levels: &Levels) -> Self {
        let (base_type, table) = match &levels.table {
            Table::Names(rows) => {
                let rows = rows.iter().map(|(least, name)| (*least, escape(name)));
                ("string", table(rows))
            }
            Table::Numbers(rows) => ("float", table(rows.iter().copied())),
        };
        Self {
            most: levels.maximum,
            table: Some(table),
            ..Self::new(levels.outcome(of), base_type)
        }
    }

    /// Its declaration, for a candidate who reads it under `label` where
    /// there is one, or else for whoever gives it by its title.
    pub(super) fn declaration(&self, label: Option<&str>) -> Element {
        let Self {
            identifier,
            base_type,
            title,
            is_given,
            least,
            most,
            table,
        } = self;
        let read = match (label, title) {
            (Some(label), _) => format!(r#" view="candidate" interpretation="{}""#, escape(label)),
            (None, Some(title)) => format!(r#" interpretation="{}""#, escape(title)),
            (None, None) => String::new(),
        };
        let given = is_given.then_some(r#" external-scored="externalMachine""#);
        let end = |name: &str, value: &Option<f64>| {
            value.map_or_else(String::new, |value| format!(r#" normal-{name}="{value}""#))
        };
        element(
            format!(
                r#"qti-outcome-declaration identifier="{identifier}"{read} cardinality="single" base-type="{base_type}"{}{}{}"#,
                given.unwrap_or_default(),
                end("minimum", least),
                end("maximum", most),
            ),
            table.clone(),
        )
    }
}

/// The least that the `total` of `sheet` can be, which the least of each score
/// it names gives. None where one of them is on no scale, or where two forms
/// of the test have another.
fn least_total(sheet: &FormatSheet, total: &Total) -> Option<f64> {
    let scores = sheet.component_scores();
    let least = |form: &Vec<String>| {
        let named = scores
            .iter()
            .filter(|of| form.iter().any(|name| name == of.identifier));
        let each: Option<Vec<f64>> = named
            .map(|of| of.scale.map(|scale| scale.least()))
            .collect();
        by_its_rule(total, form.len(), decimal::sum(&each?)).ok()
    };
    let mut forms = total.of.iter().flatten().map(least);
    let first = forms.next()??;
    let is_first =
        |least: Option<f64>| least.is_some_and(|of| decimal::difference(of, first) == 0.0);
    forms.all(is_first).then_some(first)
}

/// The table of the `rows` of a least score and what it gives.
fn table(rows: impl IntoIterator<Item = (f64, impl Display)>) -> Element {
    let entry = |(least, given): (f64, _)| {
        empty(format!(
            r#"qti-interpolation-table-entry source-value="{least}" target-value="{given}""#
        ))
    };
    let entries = rows.into_iter().map(entry);
    element("qti-interpolation-table", entries)
}

/// The outcomes of the test of `sheet`: its total, `SCORE`; the score of
/// each section with a maximum and of each score of several sections; each
/// of them that has a conversion on its scale; each level; the final score
/// across stages, with the score of each other stage, which is given from
/// outside the test; each cohort score, which is too; and, where there are
/// [`thresholds`], `PASS`, true when each score reaches its own.
pub(super) fn outcomes(sheet: &FormatSheet) -> Vec<Outcome> {
    let total = sheet.total.iter();
    let mut outcomes: Vec<Outcome> = total
        .map(|of| Outcome {
            least: least_total(sheet, of),
            ..Outcome::number("SCORE", of.maximum)
        })
        .collect();
    let scores = sheet.component_scores();
    outcomes.extend(
        scores
            .iter()
            .map(|of| Outcome::number(of.identifier, Some(of.maximum))),
    );
    outcomes.extend(scores.iter().filter_map(Outcome::scaled));
    for levels in &sheet.levels {
        outcomes.extend(levels.of.iter().map(|of| Outcome::level(of, levels)));
    }
    if let Some(stages) = &sheet.stages {
        let most = stages.scale.maximum.get();
        outcomes.push(Outcome::number(&stages.identifier, Some(most)));
        outcomes.extend(stages.given.iter().map(|stage| Outcome {
            title: Some(stage.title.clone()),
            is_given: true,
            least: Some(0.0),
            ..Outcome::number(&stage.identifier, Some(stage.maximum.get()))
        }));
    }
    let scale = sheet
        .cohort_score
        .as_ref()
        .and_then(|of| of.scale.as_deref());
    let units = cohort_units(sheet).into_iter();
    outcomes.extend(units.map(|unit| Outcome {
        is_given: true,
        ..Outcome::on(scale, format!("{}{COHORT}", unit.identifier))
    }));
    if !thresholds(sheet).is_empty() {
        outcomes.push(Outcome::new("PASS", "boolean"));
    }
    outcomes
}

/// The outcome processing of the test of `sheet`, which computes each of its
/// [`outcomes`] but those given from outside it.
pub(super) fn outcome_processing(sheet: &FormatSheet) -> Result<Element> {
    let looked_up = |identifier: String, of: &str| {
        let tag = format!(r#"qti-lookup-outcome-value identifier="{identifier}""#);
        element(tag, [variable(of)])
    };
    let mut rules = Vec::new();
    for section in sheet.sections().filter(|section| section.maximum.is_some()) {
        if section.scoring.has_decisive_trait() {
            rules.extend(decided_points(section)?);
        } else {
            rules.push(points_of(&section.identifier, [section]));
        }
    }
    rules.extend(sheet.scores.iter().map(|score| {
        let sections = sheet.sections();
        let summed = sections.filter(|section| score.sections.contains(&section.identifier));
        points_of(&score.identifier, summed)
    }));
    let scores = sheet.component_scores();
    let scaled = scores.iter().filter(|score| score.conversion.is_some());
    rules.extend(scaled.map(|score| looked_up(on_its_scale(score), score.identifier)));
    rules.extend(scores.iter().filter_map(unanswered));
    rules.extend(sheet.total.iter().map(|total| match &total.of {
        None => points_of("SCORE", sheet.sections().filter(|of| of.counted())),
        Some(forms) => total_by_form(sheet, total, forms),
    }));
    if let Some(stages) = &sheet.stages {
        rules.push(across_stages(sheet, stages));
    }
    rules.extend(untaken(sheet).iter().map(not_presented));
    let thresholds = thresholds(sheet);
    if !thresholds.is_empty() {
        let reached = thresholds.iter();
        let reached =
            reached.map(|(score, least)| element("qti-gte", [variable(score), float(*least)]));
        rules.push(set("PASS", element("qti-and", reached)));
    }
    for levels in &sheet.levels {
        let of = levels.of.iter();
        let given = of.map(|of| looked_up(levels.outcome(of), of));
        if levels.needs_pass {
            let passed = element("qti-outcome-if", iter::once(variable("PASS")).chain(given));
            let of = levels.of.iter();
            let emptied = of.map(|of| set(&levels.outcome(of), empty("qti-null")));
            let failed = element("qti-outcome-else", emptied);
            rules.push(element("qti-outcome-condition", [passed, failed]));
        } else {
            rules.extend(given);
        }
    }
    if let Some(needed) = &sheet.needs_answers {
        rules.push(withheld(sheet, needed)?);
    }
    Ok(element("qti-outcome-processing", rules))
}

/// The rule that gives the score `identifier` the points of `sections`.
fn points_of<'a>(identifier: &str, sections: impl IntoIterator<Item = &'a Section>) -> Element {
    set(identifier, sum(sections.into_iter().flat_map(points)))
}

/// The points of the questions of `section`: their `SCORE`s, or those of
/// their traits, or the score that [`decided_points`] has set.
fn points(section: &Section) -> Vec<Element> {
    let identifier = &section.identifier;
    if section.scoring.has_decisive_trait() {
        return vec![variable(identifier)];
    }
    let traits = section.scoring.traits().iter();
    let mut outcomes: Vec<&str> = traits.map(|of| of.outcome.as_str()).collect();
    if outcomes.is_empty() {
        outcomes.push("SCORE");
    }
    let weight = weight(section);
    let of = |outcome| {
        empty(format!(
            r#"qti-test-variables variable-identifier="{outcome}" section-identifier="{identifier}"{weight}"#
        ))
    };
    outcomes.into_iter().map(of).collect()
}

/// The attribute by which a question of `section` counts for its weight,
/// where it has one.
fn weight(section: &Section) -> String {
    let marks = section.question_marks.as_ref();
    marks.map_or_else(String::new, |_| format!(r#" weight-identifier="{WEIGHT}""#))
}

/// The rules that set the score of `section`, whose questions have a
/// decisive trait: each adds the traits of one question, where every decisive
/// one has points. They name the questions one by one, since
/// `qti-test-variables` gives the scores of a trait without saying whose each
/// is.
fn decided_points(section: &Section) -> Result<Vec<Element>> {
    let score = &section.identifier;
    let traits = section.scoring.traits();
    let weight = weight(section);
    let rule = |question: String| {
        let points = |of: &Trait| {
            let outcome = &of.outcome;
            empty(format!(
                r#"qti-variable identifier="{question}.{outcome}"{weight}"#
            ))
        };
        let decisive = traits.iter().filter(|of| of.decisive);
        let have_points = decisive.map(|of| element("qti-gt", [points(of), float(0.0)]));
        let added = iter::once(variable(score)).chain(traits.iter().map(points));
        let case = [element("qti-and", have_points), set(score, sum(added))];
        element("qti-outcome-condition", [element("qti-outcome-if", case)])
    };
    Ok(item_identifiers(section)?.into_iter().map(rule).collect())
}

/// The rule that gives `score` what its scale has for whoever answers none of
/// its questions, where it has something.
fn unanswered(score: &ComponentScore<'_>) -> Option<Element> {
    let given = score.scale?.unanswered?;
    let sections = score.sections.iter();
    let answered = sections.map(|section| {
        empty(format!(
            r#"qti-number-responded section-identifier="{section}""#
        ))
    });
    let none = element("qti-lt", [sum(answered), float(1.0)]);
    let case = [none, set(&on_its_scale(score), float(given))];
    Some(element(
        "qti-outcome-condition",
        [element("qti-outcome-if", case)],
    ))
}

/// Each least score of `sheet` with which a candidate passes, by the
/// outcome it is of: a score's on its scale where it has one, and the total.
pub(super) fn thresholds(sheet: &FormatSheet) -> Vec<(String, f64)> {
    let scores = sheet.component_scores().into_iter();
    let scores = scores.filter_map(|score| Some((on_its_scale(&score), score.threshold?.minimum)));
    let total = sheet.total.iter();
    let total = total.filter_map(|total| total.threshold.as_ref());
    let total = total.map(|threshold| ("SCORE".to_owned(), threshold.minimum));
    scores.chain(total).collect()
}

/// The outcome that holds `score` on its scale, where it has one, or its
/// points.
fn on_its_scale(score: &ComponentScore<'_>) -> String {
    let ending = if score.conversion.is_some() {
        SCALED
    } else {
        ""
    };
    format!("{}{ending}", score.identifier)
}

/// The scores of the parts a candidate chooses, by those parts: each score
/// of sections of those parts alone, on its scale too.
fn untaken(sheet: &FormatSheet) -> BTreeMap<BTreeSet<&str>, BTreeSet<String>> {
    let chosen = sheet.parts.iter().filter(|part| part.chosen.is_some());
    let part_of: BTreeMap<&str, &str> = chosen
        .flat_map(|part| {
            let sections = part.sections.iter();
            sections.map(|section| (section.identifier.as_str(), part.identifier.as_str()))
        })
        .collect();
    let mut untaken = BTreeMap::<_, BTreeSet<String>>::new();
    for score in sheet.component_scores() {
        let parts = score
            .sections
            .iter()
            .map(|of| part_of.get(of.as_str()).copied());
        // One of them is in a part that every candidate takes.
        let Some(parts) = parts.collect::<Option<BTreeSet<&str>>>() else {
            continue;
        };
        let scores = untaken.entry(parts).or_default();
        scores.extend([score.identifier.to_owned(), on_its_scale(&score)]);
    }
    untaken
}

/// The rule that leaves NULL each of `scores`, which are of `parts` alone,
/// where the candidate chose none of these, after the total of every section,
/// which adds a part that is not presented as 0, and before `PASS` and the
/// levels.
fn not_presented((parts, scores): (&BTreeSet<&str>, &BTreeSet<String>)) -> Element {
    emptied(
        is_without(parts.iter().copied()),
        scores.iter().map(String::as_str),
    )
}

/// Whether the candidate chose none of `parts`: also true for one who chose
/// nothing, which leaves the context variable NULL.
fn is_without<'a>(parts: impl IntoIterator<Item = &'a str>) -> Element {
    let taken = element("qti-or", parts.into_iter().map(is_chosen));
    element("qti-or", [is_null(CHOSEN), element("qti-not", [taken])])
}

/// The rule that leaves NULL each score that a candidate reads, where they
/// answered no question in one of the groups of parts `needed`. It comes last,
/// after every rule that sets one, and leaves the points, by which a router
/// routes before the parts after it are reached.
fn withheld(sheet: &FormatSheet, needed: &NeedsAnswers) -> Result<Element> {
    let mut without = Vec::new();
    for group in &needed.parts {
        let mut unanswered = Vec::new();
        for name in group {
            let mut parts = sheet.parts.iter();
            let part = parts.find(|part| part.identifier == *name);
            let part = part.ok_or_else(|| format!("needsAnswers: no part {name}"))?;
            for section in &part.sections {
                unanswered.extend(unanswered_questions(section)?);
            }
        }
        without.push(element("qti-and", unanswered));
    }
    let read = sheet.reported.iter().flat_map(|reported| reported.read());
    Ok(emptied(
        element("qti-or", without),
        read.map(|score| score.outcome.as_str()),
    ))
}

/// Whether each question of `section` is without an answer.
fn unanswered_questions(section: &Section) -> Result<Vec<Element>> {
    let mut unanswered = Vec::new();
    for item in section.items()? {
        let responses = responses(&item, section)?;
        for version in versions(section, &item) {
            let of = responses.iter();
            unanswered.extend(of.map(|response| is_null(&format!("{version}.{response}"))));
        }
    }
    Ok(unanswered)
}

/// The rule that leaves each of `scores` NULL where `condition` holds.
fn emptied<'a>(condition: Element, scores: impl Iterator<Item = &'a str>) -> Element {
    let emptied = scores.map(|score| set(score, empty("qti-null")));
    let case = element("qti-outcome-if", iter::once(condition).chain(emptied));
    element("qti-outcome-condition", [case])
}

/// The rule that sets the final score of `stages`: each score of the form
/// that the candidate took, as its percent of its share of its maximum, on the
/// scale, or NULL where another stage's score is not given, or is none that
/// the stage gives.
fn across_stages(sheet: &FormatSheet, stages: &Stages) -> Element {
    let forms = stages.percents.iter().map(|percents| {
        let given = stages.given.iter();
        let given = given.filter(|of| percents.contains_key(&of.identifier));
        let within = given.flat_map(|of| {
            let compared =
                |comparison: &str, end| element(comparison, [variable(&of.identifier), float(end)]);
            [
                compared("qti-gte", 0.0),
                compared("qti-lte", of.maximum.get()),
            ]
        });
        let shares = percents.iter().filter_map(|(name, percent)| {
            let (score, maximum) = weighed(sheet, name)?;
            let factor = percent.get() / 100.0 * stages.scale.maximum.get() / maximum;
            Some(element("qti-product", [variable(&score), float(factor)]))
        });
        Form {
            choices: sheet.choices(percents.keys()),
            needed: within.collect(),
            value: sum(shares),
        }
    });
    by_form(&stages.identifier, forms.collect())
}

/// The outcome that holds the score `name` of `sheet`, on its scale where it
/// has one, and the greatest that it can be, if there is such a score.
pub(super) fn weighed(sheet: &FormatSheet, name: &str) -> Option<(String, f64)> {
    let scores = sheet.component_scores();
    let score = scores.iter().find(|score| score.identifier == name);
    let outcome = score.map_or_else(|| name.to_owned(), on_its_scale);
    let mut outcomes = outcomes(sheet).into_iter();
    let most = outcomes.find(|of| of.identifier == outcome)?.most?;
    Some((outcome, most))
}

/// A form of the test, as a rule takes it that sets one score for each.
struct Form<'a> {
    /// The parts of it that a candidate chooses.
    choices: BTreeSet<&'a str>,
    /// What its score needs besides.
    needed: Vec<Element>,
    value: Element,
}

/// The rule that sets `score` by the one of `forms` whose parts the candidate
/// chose, all of them and none that only another form has. The score is NULL
/// for any other choice, and where the form lacks what it needs.
fn by_form(score: &str, forms: Vec<Form<'_>>) -> Element {
    let all: BTreeSet<&str> = forms.iter().flat_map(|of| &of.choices).copied().collect();
    let mut cases = Vec::new();
    for Form {
        choices,
        needed,
        value,
    } in forms
    {
        let others: Vec<&str> = all.difference(&choices).copied().collect();
        let without = (!others.is_empty()).then(|| is_without(others));
        let chosen = choices.into_iter().map(is_chosen).chain(without);
        let conditions: Vec<Element> = chosen.chain(needed).collect();
        let score = set(score, value);
        if conditions.is_empty() {
            // Nobody chooses a part, so the test has one form.
            return score;
        }
        let case = if cases.is_empty() {
            "qti-outcome-if"
        } else {
            "qti-outcome-else-if"
        };
        cases.push(element(case, [element("qti-and", conditions), score]));
    }
    let none = set(score, empty("qti-null"));
    cases.push(element("qti-outcome-else", [none]));
    element("qti-outcome-condition", cases)
}

/// The rule that sets the `total` of `sheet`, of the scores of one of the
/// `forms`.
fn total_by_form(sheet: &FormatSheet, total: &Total, forms: &[Vec<String>]) -> Element {
    let forms = forms.iter().map(|form| Form {
        choices: sheet.choices(form),
        needed: Vec::new(),
        value: combined(sheet, total, form),
    });
    by_form("SCORE", forms.collect())
}

/// The value of the `total` of the scores `of`, each on its scale where it
/// has one.
fn combined(sheet: &FormatSheet, total: &Total, of: &[String]) -> Element {
    let by =
        |operator: &str, value: Element, number: f64| element(operator, [value, float(number)]);
    let scores = sheet.component_scores();
    let named = of
        .iter()
        .filter_map(|name| scores.iter().find(|score| score.identifier == name));
    let mut value = sum(named.map(|score| variable(&on_its_scale(score))));
    if matches!(total.rule, TotalRule::Mean) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a test combines far fewer than 2^52 scores"
        )]
        let count = of.len() as f64;
        value = by("qti-divide", value, count);
    }
    if let Some(factor) = total.multiply {
        value = by("qti-product", value, factor.get());
    }
    if let Some(divisor) = total.divide {
        value = by("qti-divide", value, divisor.get());
    }
    let Some(step) = total.round_to.map(Positive::get) else {
        return value;
    };
    // The steps the score holds, rounded half up, then the score.
    let rounded = |value| {
        let tag = r#"qti-round-to rounding-mode="decimalPlaces" figures="0""#;
        element(tag, [value])
    };
    if (step - 1.0).abs() < f64::EPSILON {
        rounded(value)
    } else {
        by("qti-product", rounded(by("qti-divide", value, step)), step)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use serde_json::json;

    use super::outcomes;
    use crate::package;
    use crate::sheets::Programme;
    use crate::test_material::scores_of;

    /// The `SCORE` that the rule of `test` gives for `scaled`, the scaled
    /// score of each part of a form of it.
    fn total(test: &str, scaled: &[(&str, f64)]) -> f64 {
        let setting = r#"<qti-set-outcome-value identifier="SCORE">"#;
        let end = "</qti-set-outcome-value>";
        let rules = test.split(setting).skip(1);
        let expressions = rules.map(|rule| {
            let (expression, _) = rule.split_once(end).expect("the rule ends");
            scaled
                .iter()
                .fold(expression.to_owned(), |text, (part, value)| {
                    text.replace(
                        &format!(r#"<qti-variable identifier="{part}_SCALED"/>"#),
                        &format!(r#"<qti-base-value base-type="float">{value}</qti-base-value>"#),
                    )
                })
        });
        let expression = expressions
            .into_iter()
            .find(|expression| !expression.contains("<qti-variable"))
            .expect("a rule of these scores");
        let item = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body><p>.</p></qti-item-body>
  <qti-response-processing>{setting}{expression}{end}</qti-response-processing>
</qti-assessment-item>"#
        );
        scores_of(&item, &[json!({})])[0]
    }

    /// The scales that the owners publish for the whole test.
    #[test]
    fn a_total_of_scores_on_scales_declares_the_least_it_can_be() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes");
        let programmes = Programme::discover(&root).expect("the testing programmes");
        let least = |name: &str| {
            let programme = programmes.iter().find(|of| of.name == name);
            let sheet = &programme.expect("the programme").sheet;
            outcomes(sheet)[0].least
        };
        for (programme, expected) in [
            ("eps-topik", None),
            ("ielts-academic", Some(0.0)),
            ("jft-basic", Some(10.0)),
            ("pte-academic", Some(10.0)),
            ("toefl-ibt", Some(1.0)),
            ("toefl-itp", Some(310.0)),
            ("toeic", Some(10.0)),
            ("ukbi-adaptif", Some(200.0)),
        ] {
            assert_eq!(least(programme), expected, "{programme}");
        }
    }

    /// The bands are counted in halves and the sections of TOEFL ITP and of
    /// UKBI Adaptif in points, so that the expected total is a division of
    /// whole numbers, the half up. `programmes/<programme>/format.json` cites
    /// the rule of each owner.
    #[test]
    fn the_total_of_each_programme_that_rounds_one_is_that_of_its_owner_for_every_sum() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes");
        let tests: BTreeMap<String, String> = Programme::discover(&root)
            .expect("the testing programmes")
            .into_iter()
            .map(|programme| {
                let test = package::test(&programme.name, &programme.sheet);
                (programme.name, test.expect("the test"))
            })
            .collect();
        let total = |programme: &str, scaled: &[(&str, f64)]| total(&tests[programme], scaled);
        for halves in 0..=54_u32 {
            let each = [
                halves.min(18),
                halves.saturating_sub(18).min(18),
                halves.saturating_sub(36),
            ];
            let [listening, reading, writing] = each.map(|band| f64::from(band) / 2.0);
            let parts = [
                ("LISTENING", listening),
                ("READING", reading),
                ("WRITING", writing),
            ];
            let expected = f64::from((2 * halves + 3) / 6) / 2.0;
            for programme in ["ielts-academic", "ielts-general-training"] {
                assert_eq!(total(programme, &parts), expected, "{programme}: {parts:?}");
            }
            for (of_reading, of_writing) in [
                ("READING_ACADEMIC", "WRITING_ACADEMIC"),
                ("READING_GENERAL", "WRITING_GENERAL"),
            ] {
                let form = [
                    ("LISTENING", listening),
                    (of_reading, reading),
                    (of_writing, writing),
                ];
                assert_eq!(total("ielts-for-ukvi", &form), expected, "{form:?}");
            }
        }
        for halves in 8..=48_u32 {
            let over = halves - 8;
            let band = |part: u32| f64::from(2 + over.saturating_sub(part * 10).min(10)) / 2.0;
            let parts = [
                ("READING", band(0)),
                ("LISTENING", band(1)),
                ("WRITING", band(2)),
                ("SPEAKING", band(3)),
            ];
            let expected = f64::from((halves + 2) / 4) / 2.0;
            assert_eq!(total("toefl-ibt", &parts), expected, "toefl-ibt: {parts:?}");
        }
        for points in 93..=203_u32 {
            let over = points - 93;
            let part = |start: u32, most: u32| f64::from(31 + over.saturating_sub(start).min(most));
            let parts = [
                ("LISTENING", part(0, 37)),
                ("STRUCTURE", part(37, 37)),
                ("READING", part(74, 36)),
            ];
            let expected = f64::from((20 * points + 3) / 6);
            assert_eq!(total("toefl-itp", &parts), expected, "toefl-itp: {parts:?}");
        }
        for points in 600..=2400_u32 {
            let over = points - 600;
            let section = |start: u32| f64::from(200 + over.saturating_sub(start).min(600));
            let sections = [
                ("MENDENGARKAN", section(0)),
                ("MERESPONS_KAIDAH", section(600)),
                ("MEMBACA", section(1200)),
            ];
            let expected = f64::from((2 * points + 3) / 6);
            let given = total("ukbi-adaptif", &sections);
            assert_eq!(given, expected, "ukbi-adaptif: {sections:?}");
        }
        let examples = [([5.0, 5.0, 5.0, 5.5], 5.0), ([5.0, 5.0, 5.5, 5.5], 5.5)];
        for ([reading, listening, writing, speaking], published) in examples {
            let parts = [
                ("READING", reading),
                ("LISTENING", listening),
                ("WRITING", writing),
                ("SPEAKING", speaking),
            ];
            assert_eq!(total("toefl-ibt", &parts), published, "an example of ETS");
        }
    }
}
