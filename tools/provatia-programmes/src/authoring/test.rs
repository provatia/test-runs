//! What a test document asks for, fact by fact, so that two are compared.

use std::collections::BTreeSet;

use provatia_qti::xml::Element;

use super::Asked;
use super::scores::{Items, Outcomes, Score, raw, unknown, uses};
use crate::Result;
use crate::package::CHOSEN;

/// The elements that a test is parted into.
const TEST_PART: &str = "qti-test-part";
const SECTION: &str = "qti-assessment-section";
const ITEM: &str = "qti-assessment-item-ref";

/// Something a test asks for: of which row, and where and what it is.
pub(super) type Fact = (Asked, String);

/// The value of the attribute `name` of `element`, empty where it has none.
pub(super) fn attribute<'a>(element: &'a Element, name: &str) -> &'a str {
    element
        .attribute(None, name)
        .map_or("", |attribute| attribute.value.as_str())
}

/// The child elements `name` of `element`.
pub(super) fn named<'a>(element: &'a Element, name: &str) -> impl Iterator<Item = &'a Element> {
    element
        .elements()
        .filter(move |child| child.name.local == name)
}

/// The references of `unit`, a section or what holds sections, to the item of
/// each of its questions, in order: to the first of the versions of a
/// question, which a section within a section holds.
fn references(unit: &Element) -> Vec<&Element> {
    let mut references = Vec::new();
    for child in unit.elements() {
        match child.name.local.as_str() {
            ITEM => references.push(child),
            SECTION if unit.name.local == SECTION => {
                references.extend(self::references(child).first());
            }
            SECTION | TEST_PART => references.extend(self::references(child)),
            _ => {}
        }
    }
    references
}

/// The paths of the items of the questions of `unit`, in order.
fn items_in(unit: &Element) -> Vec<&str> {
    let references = references(unit).into_iter();
    let paths = references.map(|reference| attribute(reference, "href"));
    paths.collect()
}

/// The items of `test` and of each of its sections, of those that are
/// `scoring`.
fn items(test: &Element, scoring: &BTreeSet<String>) -> Items {
    let held = |unit| {
        let items = items_in(unit).into_iter().map(str::to_owned);
        items.filter(|item| scoring.contains(item)).collect()
    };
    let sections = named(test, TEST_PART).flat_map(|part| named(part, SECTION));
    let sections = sections.map(|section| {
        let identifier = attribute(section, "identifier").to_owned();
        (identifier, held(section))
    });
    let referenced = references(test).into_iter().map(|reference| {
        let [identifier, item] = ["identifier", "href"].map(|name| attribute(reference, name));
        (identifier.to_owned(), item.to_owned())
    });
    Items {
        referenced: referenced.collect(),
        every: held(test),
        sections: sections.collect(),
    }
}

/// What the test document `test` asks for, the scores of whose items at
/// `scoring` count. Its titles are left out, which a template words without
/// the names of testing programmes, and its maxima, which follow from its
/// questions.
pub(super) fn facts(test: &Element, scoring: &BTreeSet<String>) -> Result<BTreeSet<Fact>> {
    let mut facts = BTreeSet::new();
    unit("the test", test, scoring, &mut facts)?;
    let outcomes = Outcomes::read(test, &items(test, scoring))?;
    for Score { value, label } in outcomes.scores {
        if let Some(label) = label {
            facts.insert((Asked::Labels, format!("{} as {label}", value.text)));
        }
        facts.insert(value.fact());
    }
    for (score, least) in outcomes.least {
        facts.insert((Asked::PassMark, format!("{least} of {}", score.text)));
    }
    let chosen = outcomes.chosen.into_iter();
    facts.extend(chosen.map(|rule| (Asked::ChosenParts, rule)));
    Ok(facts)
}

/// Adds what `element`, at `place` in its test, asks for to `facts`.
fn unit(
    place: &str,
    element: &Element,
    scoring: &BTreeSet<String>,
    facts: &mut BTreeSet<Fact>,
) -> Result<()> {
    let mut add = |asked, fact: String| facts.insert((asked, format!("{place}: {fact}")));
    for stated in &element.attributes {
        let (name, value) = (stated.name.local.as_str(), &stated.value);
        match (name, value.as_str()) {
            ("identifier" | "schemaLocation" | "title" | "href", _) | ("visible", "true") => {}
            ("navigation-mode", _) => {
                add(Asked::Navigation, value.clone());
            }
            ("submission-mode", _) => {
                add(Asked::Rules, format!("{name} {value}"));
            }
            _ => return Err(unknown(&format!("{name} of {}", element.qualified))),
        }
    }
    let mut number = 0;
    for child in element.elements() {
        match child.name.local.as_str() {
            "qti-outcome-declaration" | "qti-outcome-processing" => {}
            "qti-context-declaration" => {
                // A stage's score counts by the outcome that reads it.
                if attribute(child, "identifier") == CHOSEN {
                    facts.insert((Asked::ChosenParts, raw(child)));
                }
            }
            "qti-item-session-control" => {
                facts.insert((Asked::Rules, format!("{place}: {}", raw(child))));
            }
            "qti-time-limits" => time_limits(place, child, facts)?,
            "qti-pre-condition" => {
                let asked = if uses(child, CHOSEN) {
                    Asked::ChosenParts
                } else {
                    Asked::Routing
                };
                facts.insert((asked, format!("{place}: {}", raw(child))));
            }
            "qti-weight" => {
                facts.insert((Asked::QuestionWeights, format!("{place}: {}", raw(child))));
            }
            "qti-selection" | "qti-ordering" => {
                facts.insert((Asked::Drawn, format!("{place}: {}", raw(child))));
            }
            name @ (ITEM | SECTION) if element.name.local == SECTION => {
                let question = if name == ITEM {
                    child
                } else {
                    facts.insert((Asked::Versions, format!("{place}: {}", raw(child))));
                    let mut versions = references(child).into_iter();
                    versions.next().ok_or("a question has no version")?
                };
                number += 1;
                let item = attribute(question, "href");
                facts.insert((Asked::Structure, format!("{place}: {number} is {item}")));
                unit(item, question, scoring, facts)?;
            }
            TEST_PART | SECTION => {
                let held = items_in(child);
                let counted = held.iter().find(|item| scoring.contains(**item));
                let first = counted.or(held.first()).copied().unwrap_or_default();
                let place = format!("{} from {first} on", child.name.local);
                let mut asked = BTreeSet::from([(Asked::Structure, place.clone())]);
                unit(&place, child, scoring, &mut asked)?;
                facts.extend(asked.into_iter().map(|(asked, fact)| match counted {
                    Some(_) => (asked, fact),
                    None => (Asked::Uncounted, fact),
                }));
            }
            other => return Err(unknown(other)),
        }
    }
    Ok(())
}

/// Adds the times that `limits` gives `place` to `facts`.
fn time_limits(place: &str, limits: &Element, facts: &mut BTreeSet<Fact>) -> Result<()> {
    for stated in &limits.attributes {
        let asked = match stated.name.local.as_str() {
            "max-time" => Asked::TimeLimits,
            "min-time" => Asked::LeastTimes,
            "allow-late-submission" => Asked::LateAnswers,
            other => return Err(unknown(other)),
        };
        facts.insert((asked, format!("{place}: {}", stated.value)));
    }
    Ok(())
}
