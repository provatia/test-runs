//! How the response to a question becomes its score: the declarations and
//! the response processing that say so, written, and the points read from
//! them.

use std::fmt;

use provatia_qti::StandardTemplate;

use super::points::{Points, Total};
use super::texts::Text;
use super::tree::{Element, Node, every};
use super::{EXPLANATION, FEEDBACK, RESPONSE, SCORE};

/// The template that gives 1 point for the right response and 0 for
/// another or none.
const MATCH_CORRECT: &str =
    "https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml";

/// The template that gives what the mapping of the response does, and 0 for
/// none.
const MAP_RESPONSE: &str = "https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml";

/// The element that holds the guide for markers.
pub(super) const RUBRIC: &str = "qti-rubric-block";

/// How a question, or a part of one, is scored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Scoring {
    /// By these points for a right response, and less `cost` for another.
    Right {
        /// What a right response passes.
        test: Test,
        /// What it gives.
        points: Points,
        /// What another response takes away.
        cost: Points,
    },
    /// By the mapping of a response.
    Mapped {
        /// The response variable.
        response: String,
        /// The most points it gives.
        greatest: Total,
        /// What a right response passes.
        right: Test,
    },
    /// By a marker, who gives these points at most.
    Marked(Points),
    /// By these points where every test is passed, and 0 otherwise.
    Together {
        /// The tests, at least one.
        tests: Vec<Test>,
        /// What passing them gives.
        points: Points,
    },
    /// By the sum of what each gives.
    Sum(Vec<Self>),
}

/// What a right response passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Test {
    /// The variable holds its correct response.
    Correct(String),
    /// The variable matches one of the patterns.
    Patterns {
        /// The response variable.
        response: String,
        /// The patterns.
        patterns: Vec<String>,
    },
    /// The mapping of the variable gives these points or more.
    Reaches {
        /// The response variable.
        response: String,
        /// The points.
        points: Points,
    },
}

impl Test {
    /// The response variable it reads.
    fn response(&self) -> &str {
        match self {
            Self::Correct(response)
            | Self::Patterns { response, .. }
            | Self::Reaches { response, .. } => response,
        }
    }

    /// The test as an expression.
    fn expression(&self) -> Element {
        let response = self.response();
        match self {
            Self::Correct(_) => Element::new("qti-match")
                .child(variable(response))
                .child(Element::new("qti-correct").with("identifier", response)),
            Self::Patterns { patterns, .. } => {
                let mut tests = patterns.iter().map(|pattern| {
                    Element::new("qti-pattern-match")
                        .with("pattern", pattern)
                        .child(variable(response))
                });
                match (tests.next(), patterns.len()) {
                    (Some(test), 1) => test,
                    (first, _) => first
                        .into_iter()
                        .chain(tests)
                        .fold(Element::new("qti-or"), Element::child),
                }
            }
            Self::Reaches { points, .. } => Element::new("qti-gte")
                .child(map_response(response))
                .child(base_value("float", points)),
        }
    }
}

impl Scoring {
    /// The most points it gives.
    fn greatest(&self) -> Total {
        match self {
            Self::Right { points, .. } | Self::Marked(points) | Self::Together { points, .. } => {
                (*points).into()
            }
            Self::Mapped { greatest, .. } => *greatest,
            Self::Sum(parts) => parts.iter().map(Self::greatest).sum(),
        }
    }

    /// What passes where the whole response is right.
    pub(super) fn into_tests(self) -> Vec<Test> {
        match self {
            Self::Right { test, .. } => vec![test],
            Self::Mapped { right, .. } => vec![right],
            Self::Marked(_) => Vec::new(),
            Self::Together { tests, .. } => tests,
            Self::Sum(parts) => parts.into_iter().flat_map(Self::into_tests).collect(),
        }
    }

    /// The declaration of the score.
    pub(super) fn declaration(&self) -> Element {
        let score = outcome(SCORE, "float").with("normal-maximum", self.greatest());
        match self {
            Self::Marked(_) => score
                .with("normal-minimum", Points::ZERO)
                .with("external-scored", "human"),
            _ => score,
        }
    }

    /// The processing of the responses, if there is any, after which the
    /// explanation is shown where the question is `explained`. A standard
    /// template says it where one does.
    pub(super) fn processing(&self, explained: bool) -> Option<Element> {
        let processing = Element::new("qti-response-processing");
        let template = match self {
            Self::Right {
                test: Test::Correct(response),
                points: Points::ONE,
                cost: Points::ZERO,
            } if response == RESPONSE => Some(MATCH_CORRECT),
            Self::Mapped { response, .. } if response == RESPONSE => Some(MAP_RESPONSE),
            _ => None,
        };
        if let Some(template) = template.filter(|_| !explained) {
            return Some(processing.with("template", template));
        }
        let show = explained.then(|| set(FEEDBACK, base_value("identifier", EXPLANATION)));
        let mut rules = self.conditions(false);
        rules.extend(show);
        (!rules.is_empty()).then(|| processing.children(rules.into_iter().map(Node::Element)))
    }

    /// The conditions that set the score, or that add to it as `parts` of a
    /// question do; none where a marker scores.
    fn conditions(&self, parts: bool) -> Vec<Element> {
        let score = |value: Element| {
            let sum = |value| Element::new("qti-sum").child(variable(SCORE)).child(value);
            set(SCORE, if parts { sum(value) } else { value })
        };
        let gives = |points: &dyn fmt::Display| score(base_value("float", points));
        let blank = |response: &str| {
            let blank = Element::new("qti-response-if")
                .child(Element::new("qti-is-null").child(variable(response)));
            if parts {
                blank
            } else {
                blank.child(gives(&Points::ZERO))
            }
        };
        let rest = Element::new("qti-response-else");
        let branches = match self {
            Self::Right { test, points, cost } => {
                let right = Element::new("qti-response-else-if")
                    .child(test.expression())
                    .child(gives(points));
                let mut branches = vec![blank(test.response()), right];
                if !parts || !cost.is_zero() {
                    branches.push(rest.child(gives(&cost.taken())));
                }
                branches
            }
            Self::Mapped { response, .. } => {
                vec![blank(response), rest.child(score(map_response(response)))]
            }
            Self::Together { tests, points } => {
                let all = Element::new("qti-and")
                    .children(tests.iter().map(|test| Node::Element(test.expression())));
                let right = Element::new("qti-response-if")
                    .child(all)
                    .child(gives(points));
                let mut branches = vec![right];
                if !parts {
                    branches.push(rest.child(gives(&Points::ZERO)));
                }
                branches
            }
            Self::Sum(parts) => {
                return parts
                    .iter()
                    .flat_map(|part| part.conditions(true))
                    .collect();
            }
            Self::Marked(_) => return Vec::new(),
        };
        let branches = branches.into_iter().map(Node::Element);
        vec![Element::new("qti-response-condition").children(branches)]
    }
}

/// The declaration of the response `identifier` of `base_type` that a
/// marker reads.
pub(super) fn open_response(identifier: &str, base_type: &str) -> Element {
    Element::new("qti-response-declaration")
        .with("identifier", identifier)
        .with("cardinality", "single")
        .with("base-type", base_type)
}

/// The block that shows `text` to markers alone.
pub(super) fn guide(text: &Text) -> Node {
    rubric(("scoring", "scorer"), text)
}

/// The block of `text` for a use and a view.
pub(super) fn rubric((purpose, view): (&str, &str), text: &Text) -> Node {
    let content = Element::new("qti-content-body").children(text.nodes().iter().cloned());
    let block = Element::new(RUBRIC)
        .with("use", purpose)
        .with("view", view)
        .child(content);
    Node::Element(block)
}

/// The declaration of the outcome `identifier` of one value.
pub(super) fn outcome(identifier: &str, base_type: &str) -> Element {
    Element::new("qti-outcome-declaration")
        .with("identifier", identifier)
        .with("cardinality", "single")
        .with("base-type", base_type)
}

/// The declaration of the response `identifier`, of which `right` are the
/// values that are right.
pub(super) fn response<'a>(
    identifier: &str,
    cardinality: &str,
    base_type: &str,
    right: impl IntoIterator<Item = &'a str>,
) -> Element {
    let values = right
        .into_iter()
        .map(|value| Element::new("qti-value").text(value));
    let correct = values.fold(Element::new("qti-correct-response"), Element::child);
    Element::new("qti-response-declaration")
        .with("identifier", identifier)
        .with("cardinality", cardinality)
        .with("base-type", base_type)
        .child(correct)
}

/// The mapping of `entries`, each a value and the points it gives, which
/// takes `cost` away for any other value.
pub(super) fn mapping<'a>(
    entries: impl IntoIterator<Item = (&'a str, Points)>,
    cost: Points,
) -> Element {
    entries.into_iter().fold(
        Element::new("qti-mapping").with("default-value", cost.taken()),
        |mapping, (key, points)| {
            mapping.child(
                Element::new("qti-map-entry")
                    .with("map-key", key)
                    .with("mapped-value", points),
            )
        },
    )
}

/// The rule that sets the outcome `identifier` to `value`.
fn set(identifier: &str, value: Element) -> Element {
    Element::new("qti-set-outcome-value")
        .with("identifier", identifier)
        .child(value)
}

/// The value `value` of `base_type`.
fn base_value(base_type: &str, value: impl ToString) -> Element {
    Element::new("qti-base-value")
        .with("base-type", base_type)
        .text(value)
}

/// The value of the variable `identifier`.
fn variable(identifier: &str) -> Element {
    Element::new("qti-variable").with("identifier", identifier)
}

/// What the mapping of the response `identifier` gives.
fn map_response(identifier: &str) -> Element {
    Element::new("qti-map-response").with("identifier", identifier)
}

/// The rules of `processing` that score the response `identifier`: all of
/// them where a template does.
pub(super) fn rules_of<'a>(processing: &'a Element, identifier: &str) -> Option<&'a Element> {
    if processing.attribute("template").is_some() {
        return Some(processing);
    }
    processing
        .all("qti-response-condition")
        .find(|condition| reads(condition, identifier))
}

/// Whether `rules` read the variable `identifier`.
fn reads(rules: &Element, identifier: &str) -> bool {
    let readers = ["qti-variable", "qti-correct", "qti-map-response"];
    every(&rules.content).any(|element| {
        readers.contains(&element.name.as_str())
            && element.attribute("identifier") == Some(identifier)
    })
}

/// The points that `rules` give the right response without a mapping, if
/// they do.
pub(super) fn points_when_right(rules: &Element) -> Option<Points> {
    let template = rules.attribute("template");
    if template.and_then(StandardTemplate::from_uri) == Some(StandardTemplate::MatchCorrect) {
        return Some(Points::ONE);
    }
    score_of(rules.find("qti-response-else-if")?)?.parse().ok()
}

/// The points that `rules` give where several tests are all passed, if they
/// do.
pub(super) fn points_together(rules: &Element) -> Option<Points> {
    let branch = rules.find("qti-response-if")?;
    branch.first("qti-and")?;
    score_of(branch)?.parse().ok()
}

/// Whether `processing` scores a text with gaps: by the sum of what each
/// gives, or by points where all are right.
pub(super) fn is_of_gaps(processing: &Element) -> bool {
    processing.find("qti-sum").is_some() || points_together(processing).is_some()
}

/// What `rules` take away for another response than the right one.
pub(super) fn cost_when_wrong(rules: &Element) -> Points {
    rules
        .find("qti-response-else")
        .and_then(score_of)
        .and_then(|score| score.strip_prefix('-')?.parse().ok())
        .unwrap_or(Points::ZERO)
}

/// The score that `branch` of a condition sets, or adds.
fn score_of(branch: &Element) -> Option<String> {
    let value = branch
        .first("qti-set-outcome-value")?
        .find("qti-base-value")?;
    Some(value.characters().trim().to_owned())
}

/// The patterns in `rules` that the response `identifier` may match.
pub(super) fn patterns(rules: Option<&Element>, identifier: &str) -> Vec<String> {
    let tests = rules.into_iter().flat_map(|rules| every(&rules.content));
    tests
        .filter(|test| test.name == "qti-pattern-match" && reads(test, identifier))
        .filter_map(|test| test.attribute("pattern").map(ToOwned::to_owned))
        .collect()
}

/// What a mapping of a response gives.
pub(super) struct Mapped<'a> {
    /// Each value it names, and its points.
    pub(super) entries: Vec<(&'a str, Points)>,
    /// What any other value takes away.
    pub(super) cost: Points,
}

impl<'a> Mapped<'a> {
    /// The mapping of the response `declaration`, if it has one, as far as
    /// a question states its numbers.
    pub(super) fn of(declaration: &'a Element) -> Option<Self> {
        let mapping = declaration.first("qti-mapping")?;
        let entries = mapping.all("qti-map-entry").filter_map(|entry| {
            let points = entry.attribute("mapped-value")?.trim().parse().ok()?;
            Some((entry.attribute("map-key")?, points))
        });
        let cost = mapping
            .attribute("default-value")
            .and_then(|value| value.trim().strip_prefix('-')?.parse().ok());
        Some(Self {
            entries: entries.collect(),
            cost: cost.unwrap_or(Points::ZERO),
        })
    }

    /// The points of a right value, which are the most that one is given.
    pub(super) fn points(&self) -> Option<Points> {
        self.entries.iter().map(|(_, points)| *points).max()
    }
}

/// The values of the right response that `declaration` states.
pub(super) fn right_values(declaration: &Element) -> Vec<String> {
    declaration
        .first("qti-correct-response")
        .into_iter()
        .flat_map(|correct| correct.all("qti-value"))
        .map(|value| value.characters().trim().to_owned())
        .collect()
}
