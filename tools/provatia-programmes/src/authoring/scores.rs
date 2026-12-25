//! What each score of a test says, whatever its outcome is called, so that
//! the scores of two tests are compared.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::xml::{Element, Node};

use super::Asked;
use super::questions::SCORE;
use super::test::{Fact, attribute, named};
use crate::Result;
use crate::package::CHOSEN;

/// The value of an outcome.
#[derive(Debug, Clone)]
pub(super) struct Value {
    /// What it is computed from, in words that two tests share.
    pub(super) text: String,
    /// What has to be written for it.
    pub(super) asked: Asked,
    /// The items whose points it sums, where it does nothing else.
    items: Option<BTreeSet<String>>,
    /// Whether it sums points that a marker gives for one trait of an answer.
    by_trait: bool,
}

impl Value {
    fn points(items: BTreeSet<String>) -> Self {
        let paths: Vec<&str> = items.iter().map(String::as_str).collect();
        let text = format!("the points of {}", paths.join(", "));
        Self {
            items: Some(items),
            ..Self::of(Asked::Scores, text)
        }
    }

    fn of(asked: Asked, text: String) -> Self {
        Self {
            text,
            asked,
            items: None,
            by_trait: false,
        }
    }

    /// The points of `items`, for one trait of each answer.
    fn by_trait(items: BTreeSet<String>) -> Self {
        Self {
            by_trait: true,
            ..Self::points(items)
        }
    }

    /// What it asks for as a score of its own. A score computed from it asks
    /// for the points alone, however a marker gives them.
    pub(super) fn fact(self) -> Fact {
        let how = if self.by_trait { ", by trait" } else { "" };
        (self.asked, self.text + how)
    }
}

/// An outcome of a test that a rule sets, or that another program scores.
#[derive(Debug)]
pub(super) struct Score {
    pub(super) value: Value,
    /// The label by which candidates read it.
    pub(super) label: Option<String>,
}

/// The items that the test and each of its sections hold, of those that give
/// a score.
#[derive(Debug)]
pub(super) struct Items {
    /// The item of each reference, by the identifier of the reference.
    pub(super) referenced: BTreeMap<String, String>,
    pub(super) every: BTreeSet<String>,
    pub(super) sections: BTreeMap<String, BTreeSet<String>>,
}

/// What the outcomes of a test say.
#[derive(Debug, Default)]
pub(super) struct Outcomes {
    pub(super) scores: Vec<Score>,
    /// The least of each score with which a candidate passes.
    pub(super) least: Vec<(Value, String)>,
    /// The rules that give a test part not chosen no score.
    pub(super) chosen: Vec<String>,
}

impl Outcomes {
    /// What the outcomes of the test `document` say, whose sections hold `items`.
    pub(super) fn read(document: &Element, items: &Items) -> Result<Self> {
        let mut outcomes = Self::default();
        let mut values: BTreeMap<String, Value> = BTreeMap::new();
        for declaration in named(document, "qti-context-declaration") {
            let identifier = attribute(declaration, "identifier");
            let text = format!("the context {identifier}");
            values.insert(identifier.to_owned(), Value::of(Asked::EarlierStages, text));
        }
        let declared: BTreeMap<&str, &Element> = named(document, "qti-outcome-declaration")
            .map(|declaration| (attribute(declaration, "identifier"), declaration))
            .collect();
        for (&identifier, declaration) in &declared {
            if !attribute(declaration, "external-scored").is_empty() {
                let score = Value::of(Asked::CohortScores, identifier.to_owned());
                values.insert(identifier.to_owned(), score);
            }
        }
        // The totals of the forms of the test, of which a candidate chose one.
        let mut of_forms = Vec::new();
        let rules = named(document, "qti-outcome-processing").flat_map(Element::elements);
        for rule in rules {
            let identifier = attribute(rule, "identifier");
            let computed = rule.elements().next().ok_or("a rule computes nothing")?;
            let value = match rule.name.local.as_str() {
                "qti-outcome-condition" if uses(rule, CHOSEN) => {
                    outcomes.chosen.push(raw(rule));
                    let cases = rule.elements();
                    for set in cases.flat_map(|case| named(case, "qti-set-outcome-value")) {
                        let given = set.elements().next().ok_or("a rule computes nothing")?;
                        if given.name.local != "qti-null" {
                            let of = attribute(set, "identifier").to_owned();
                            of_forms.push((of, value(given, &values, items)?));
                        }
                    }
                    continue;
                }
                // Adds the points of one answer to a score, unless a trait
                // that decides over them has none.
                "qti-outcome-condition" => {
                    let set = named(computed, "qti-set-outcome-value").next();
                    let sum = set.and_then(|set| Some((set, set.elements().next()?)));
                    let (set, sum) = sum.ok_or_else(|| unknown("qti-outcome-condition"))?;
                    let score = attribute(set, "identifier").to_owned();
                    let before = || Value::points(BTreeSet::new());
                    values.entry(score.clone()).or_insert_with(before);
                    let sum = value(sum, &values, items)?;
                    if !sum.by_trait {
                        return Err(unknown("qti-outcome-condition"));
                    }
                    values.insert(score, sum);
                    continue;
                }
                "qti-set-outcome-value" if computed.name.local == "qti-and" => {
                    for least in computed.elements() {
                        outcomes.least.push(reached(least, &values, items)?);
                    }
                    continue;
                }
                "qti-set-outcome-value" => value(computed, &values, items)?,
                "qti-lookup-outcome-value" => {
                    let of = value(computed, &values, items)?.text;
                    let table = declared
                        .get(identifier)
                        .copied()
                        .map_or_default(raw_content);
                    Value::of(Asked::Tables, format!("the row for {of} in {table}"))
                }
                other => return Err(unknown(other)),
            };
            values.insert(identifier.to_owned(), value);
        }
        for (identifier, declaration) in declared {
            let of_forms = of_forms.iter().filter(|(of, _)| of == identifier);
            let mut given: Vec<Value> = of_forms.map(|(_, value)| value.clone()).collect();
            given.extend(values.remove(identifier));
            if given.is_empty() && attribute(declaration, "base-type") != "boolean" {
                return Err(format!("the outcome {identifier} is set by no rule").into());
            }
            let is_read = attribute(declaration, "view") == "candidate";
            outcomes.scores.extend(given.into_iter().map(|value| Score {
                value,
                label: is_read.then(|| attribute(declaration, "interpretation").to_owned()),
            }));
        }
        Ok(outcomes)
    }
}

/// The score and its least that `comparison` asks for.
fn reached(
    comparison: &Element,
    values: &BTreeMap<String, Value>,
    items: &Items,
) -> Result<(Value, String)> {
    let mut operands = comparison.elements();
    match (
        comparison.name.local.as_str(),
        operands.next(),
        operands.next(),
    ) {
        ("qti-gte", Some(score), Some(least)) => Ok((value(score, values, items)?, number(least))),
        (other, ..) => Err(unknown(other)),
    }
}

/// What `expression` computes from the outcomes `values` and from `items`.
fn value(expression: &Element, values: &BTreeMap<String, Value>, items: &Items) -> Result<Value> {
    let operands = expression
        .elements()
        .map(|operand| value(operand, values, items));
    let operands: Vec<Value> = operands.collect::<Result<_>>()?;
    match expression.name.local.as_str() {
        "qti-base-value" => Ok(Value::of(Asked::Computed, number(expression))),
        "qti-variable" => {
            let identifier = attribute(expression, "identifier");
            if let Some((reference, _)) = identifier.split_once('.') {
                let item = items.referenced.get(reference).cloned();
                let item = item.ok_or_else(|| format!("{identifier} is of no item"))?;
                return Ok(Value::by_trait(BTreeSet::from([item])));
            }
            let known = values.get(identifier).cloned();
            known.ok_or_else(|| format!("{identifier} is read before it is set").into())
        }
        "qti-test-variables" => summed(expression, items),
        "qti-sum" if operands.iter().all(|operand| operand.items.is_some()) => {
            let by_trait = operands.iter().any(|operand| operand.by_trait);
            let items = operands.into_iter().filter_map(|operand| operand.items);
            Ok(Value {
                by_trait,
                ..Value::points(items.flatten().collect())
            })
        }
        "qti-sum" if let [only] = operands.as_slice() => Ok(only.clone()),
        name @ ("qti-sum" | "qti-product" | "qti-divide" | "qti-round-to") => {
            let texts: Vec<&str> = operands
                .iter()
                .map(|operand| operand.text.as_str())
                .collect();
            let of_a_stage = operands
                .iter()
                .any(|operand| operand.asked == Asked::EarlierStages);
            let asked = if of_a_stage {
                Asked::EarlierStages
            } else {
                Asked::Computed
            };
            Ok(Value::of(
                asked,
                format!("{name} of ({})", texts.join("; ")),
            ))
        }
        other => Err(unknown(other)),
    }
}

/// The sum of the points of the items that `variables` names.
fn summed(variables: &Element, items: &Items) -> Result<Value> {
    let mut summed = items.every.clone();
    let mut outcome = SCORE;
    let mut weight = None;
    for stated in &variables.attributes {
        let value = &stated.value;
        match stated.name.local.as_str() {
            "variable-identifier" => outcome = value,
            "section-identifier" => {
                let sections = value.split_whitespace();
                let held = sections.filter_map(|section| items.sections.get(section));
                summed = held.flatten().cloned().collect();
            }
            "weight-identifier" => weight = Some(value),
            other => return Err(unknown(other)),
        }
    }
    if outcome != SCORE {
        return Ok(Value::by_trait(summed));
    }
    let points = Value::points(summed);
    Ok(match weight {
        Some(weight) => {
            let text = format!("{}, each times its {weight}", points.text);
            Value::of(Asked::QuestionWeights, text)
        }
        None => points,
    })
}

/// The number that `base` states, however it is written.
fn number(base: &Element) -> String {
    let text = text(base);
    text.parse::<f64>()
        .map_or(text, |number| number.to_string())
}

/// The text of `element`, without the spaces around it.
fn text(element: &Element) -> String {
    let texts = element.content.iter().filter_map(|node| match node {
        Node::Text { text, .. } => Some(text.as_str()),
        Node::Element(_) => None,
    });
    texts.collect::<String>().trim().to_owned()
}

/// Whether `element` or anything in it reads the variable `identifier`.
pub(super) fn uses(element: &Element, identifier: &str) -> bool {
    (element.name.local == "qti-variable" && attribute(element, "identifier") == identifier)
        || element.elements().any(|child| uses(child, identifier))
}

/// `element` as a text that two documents share when it says the same.
pub(super) fn raw(element: &Element) -> String {
    let mut attributes: Vec<String> = element
        .attributes
        .iter()
        .map(|attribute| format!(" {}={}", attribute.name.local, attribute.value))
        .collect();
    attributes.sort_unstable();
    let name = &element.name.local;
    let content = format!("{}{}", text(element), raw_content(element));
    format!("{name}{}[{content}]", attributes.concat())
}

/// The elements in `element` as such a text.
fn raw_content(element: &Element) -> String {
    element.elements().map(raw).collect()
}

/// The error of a construct that a reference simulation uses and this
/// comparison does not know, so that it is given its row.
pub(super) fn unknown(construct: &str) -> Box<dyn std::error::Error> {
    format!("{construct}: the matrix does not say who writes it").into()
}
