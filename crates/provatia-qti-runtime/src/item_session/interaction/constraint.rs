//! The constraints an interaction declares on a valid response, which an
//! attempt ending under `validate-responses` must meet: minimum choices,
//! associations, strings, and plays, the uses of each choice, the gaps
//! required, and a pattern mask (QTI 3.0.1 information model, section
//! 7.19.7: "the candidates are not allowed to submit the item until they
//! have provided valid responses for all interactions"). A constraint
//! counts only the choices the session shows, since the candidate can
//! select no other.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use provatia_qti::content::{AssociableAttributes, BodyPart, GapChoice, SimpleMatchSet};
use provatia_qti::{AssessmentItem, Identifier, Lexical, Single, VariableValue};

use crate::expression::{Pattern, Patterns};
use crate::unsupported::ItemSupportError;

/// A constraint the response to an interaction must meet.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Constraint {
    /// At least this many points.
    Points(u64),
    /// At least the minimum of choices selected or ordered, or every one of
    /// these choices that the session shows where it shows fewer, as the
    /// highest minimum asks of an order or graphic order interaction
    /// without `min-choices`.
    Choices {
        minimum: u64,
        choices: Vec<Identifier>,
    },
    /// At least the minimum of pairs, while the session shows each of these
    /// choices: those left may not allow the minimum (interpretation
    /// INT-085).
    Pairs {
        minimum: u64,
        choices: Vec<Identifier>,
    },
    /// Each choice of the map that the session shows in at least its
    /// number of pairs, as the source of a directed pair when the flag
    /// holds, as its target when it does not, and in either place of an
    /// undirected pair, which the map holds with the flag set.
    Uses(BTreeMap<(Identifier, bool), u64>),
    /// Each of these gaps that the session shows filled: the target of a
    /// pair.
    Gaps(Vec<Identifier>),
    /// At least this many strings that are not empty.
    Strings(u64),
    /// Every string matching the pattern mask: one too long to be matched
    /// against it ([`Pattern::matches`]) is not taken to match
    /// (interpretation INT-053).
    Mask(Pattern),
    /// At least this many plays.
    Plays(u64),
}

impl Constraint {
    /// Checks `value`, the response, against the constraint, `shown` saying
    /// whether the session shows a choice of the interaction, and returns
    /// every violation found: one for each choice used too little and each
    /// gap left unfilled, and at most one for any other constraint.
    pub(crate) fn check(
        &self,
        value: &VariableValue,
        shown: impl Fn(&Identifier) -> bool,
    ) -> Vec<Violation> {
        let count = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
        let pairs = || {
            value.singles().filter_map(|single| match single {
                Single::Pair(pair) => Some((pair, false)),
                Single::DirectedPair(pair) => Some((pair, true)),
                _ => None,
            })
        };
        let at_least = |found: usize, required: u64, violation: fn(u64) -> Violation| {
            if count(found) < required {
                vec![violation(required)]
            } else {
                Vec::new()
            }
        };
        match self {
            Constraint::Points(required) => {
                at_least(value.singles().count(), *required, Violation::TooFewChoices)
            }
            Constraint::Choices { minimum, choices } => {
                let shown = count(choices.iter().filter(|choice| shown(choice)).count());
                at_least(
                    value.singles().count(),
                    (*minimum).min(shown),
                    Violation::TooFewChoices,
                )
            }
            Constraint::Pairs { minimum, choices } => {
                let required = if choices.iter().all(&shown) {
                    *minimum
                } else {
                    0
                };
                at_least(pairs().count(), required, Violation::TooFewPairs)
            }
            Constraint::Uses(minimums) => {
                let mut uses: BTreeMap<(&Identifier, bool), u64> = BTreeMap::new();
                for (pair, directed) in pairs() {
                    let ends = if directed {
                        [(&pair.first, true), (&pair.second, false)]
                    } else {
                        [(&pair.first, true), (&pair.second, true)]
                    };
                    for end in ends {
                        *uses.entry(end).or_default() += 1;
                    }
                }
                minimums
                    .iter()
                    .filter(|((choice, source), required)| {
                        shown(choice)
                            && uses.get(&(choice, *source)).copied().unwrap_or(0) < **required
                    })
                    .map(|((choice, _), required)| Violation::ChoiceUnderused {
                        choice: choice.clone(),
                        required: *required,
                    })
                    .collect()
            }
            Constraint::Gaps(gaps) => {
                let filled: BTreeSet<&Identifier> = pairs().map(|(pair, _)| &pair.second).collect();
                gaps.iter()
                    .filter(|gap| shown(gap) && !filled.contains(gap))
                    .map(|gap| Violation::UnfilledGap(gap.clone()))
                    .collect()
            }
            // An extended text interaction bound to an integer or a float
            // variable takes each string as a number (section 2.4.2.3), so
            // each number counts as a string entered, and a record, the
            // fields of one string, as one.
            Constraint::Strings(required) => {
                let entered = match value {
                    VariableValue::Record(_) => 1,
                    _ => value
                        .singles()
                        .filter(|single| !matches!(single, Single::String(text) if text.is_empty()))
                        .count(),
                };
                at_least(entered, *required, Violation::TooFewStrings)
            }
            // NULL and the empty string are no response, which min-strings
            // and required alone constrain (interpretation INT-042).
            Constraint::Mask(pattern) => {
                let mismatched = value.singles().any(|single| {
                    matches!(single, Single::String(text) if !text.is_empty() && pattern.matches(text) != Some(true))
                });
                if mismatched {
                    vec![Violation::PatternMask]
                } else {
                    Vec::new()
                }
            }
            Constraint::Plays(required) => {
                let plays = match value {
                    VariableValue::Single(Single::Integer(plays)) => *plays,
                    _ => 0,
                };
                at_least(
                    usize::try_from(plays).unwrap_or(0),
                    *required,
                    Violation::TooFewPlays,
                )
            }
        }
    }
}

/// A constraint an interaction declares that a response does not meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// Its choices or points are fewer than this number: the interaction's
    /// `min-choices`, the choices shown of an order interaction without
    /// one, or 1 where a choice is required.
    TooFewChoices(u64),
    /// Its pairs are fewer than the interaction's `min-associations`, this
    /// number.
    TooFewPairs(u64),
    /// It puts a choice in fewer pairs than its `match-min`.
    ChoiceUnderused {
        /// The choice.
        choice: Identifier,
        /// Its `match-min`.
        required: u64,
    },
    /// It leaves this required gap unfilled.
    UnfilledGap(Identifier),
    /// Its strings that are not empty fall short of the interaction's
    /// `min-strings`, this number.
    TooFewStrings(u64),
    /// A string of it does not match the interaction's `pattern-mask`.
    PatternMask,
    /// The media has been played fewer times than the interaction's
    /// `min-plays`, this number.
    TooFewPlays(u64),
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Violation::TooFewChoices(required) => {
                write!(f, "selects fewer choices than the {required} required")
            }
            Violation::TooFewPairs(required) => {
                write!(f, "makes fewer pairs than the {required} required")
            }
            Violation::ChoiceUnderused { choice, required } => {
                write!(
                    f,
                    "puts {choice} in fewer pairs than its match-min, {required}"
                )
            }
            Violation::UnfilledGap(gap) => write!(f, "leaves the required gap {gap} unfilled"),
            Violation::TooFewStrings(required) => {
                write!(f, "enters fewer strings than the {required} required")
            }
            Violation::PatternMask => f.write_str("does not match its pattern mask"),
            Violation::TooFewPlays(required) => write!(
                f,
                "follows fewer plays of its media than the {required} required"
            ),
        }
    }
}

/// The constraints of the interactions of `item`, by the response variable
/// each constrains, each pattern mask compiled into `patterns`, or a
/// pattern mask the runtime does not compile.
pub(crate) fn constraints(
    item: &AssessmentItem,
    patterns: &Patterns,
) -> Result<BTreeMap<Identifier, Vec<Constraint>>, ItemSupportError> {
    let mut found: BTreeMap<Identifier, Vec<Constraint>> = BTreeMap::new();
    let mut failure = None;
    if let Some(body) = &item.item_body {
        body.visit(|part| match constraints_of(part, patterns) {
            Ok(constraints) => {
                for (response, constraint) in constraints {
                    found.entry(response.clone()).or_default().push(constraint);
                }
            }
            Err(unsupported) => {
                failure.get_or_insert(unsupported);
            }
        });
    }
    match failure {
        Some(failure) => Err(failure),
        None => Ok(found),
    }
}

/// The constraints `part` declares, each with the response variable it
/// constrains, when it is an interaction. A pattern mask is compiled into
/// `patterns`.
fn constraints_of<'p>(
    part: BodyPart<'p>,
    patterns: &Patterns,
) -> Result<Vec<(&'p Identifier, Constraint)>, ItemSupportError> {
    let Some(response) = part.response_identifier() else {
        return Ok(Vec::new());
    };
    let (typed, mask) = match part {
        BodyPart::ExtendedTextInteraction(interaction) => (
            interaction.string_identifier.as_ref(),
            interaction.pattern_mask.as_deref(),
        ),
        BodyPart::TextEntryInteraction(interaction) => (
            interaction.string_identifier.as_ref(),
            interaction.pattern_mask.as_deref(),
        ),
        _ => (None, None),
    };
    let mut constraints: Vec<(&Identifier, Constraint)> = minimums(part)
        .into_iter()
        .map(|constraint| (response, constraint))
        .collect();
    if let Some(mask) = mask {
        // A mask constrains the string typed, which a text interaction bound
        // to a number captures in its string-identifier variable.
        constraints.push((
            typed.unwrap_or(response),
            Constraint::Mask(patterns.compile(mask)?),
        ));
    }
    Ok(constraints)
}

/// The minimums `part` declares when it is an interaction. One absent from
/// the document is 0, the default of the QTI 3.0.1 XSD, which any response
/// meets.
fn minimums(part: BodyPart<'_>) -> Vec<Constraint> {
    let choices = |minimum| {
        vec![Constraint::Choices {
            minimum,
            choices: offered(part),
        }]
    };
    let pairs = |min_associations| Constraint::Pairs {
        minimum: minimum(min_associations),
        choices: offered(part),
    };
    // Without min-choices, every choice must be ordered (sections 5.97.2
    // and 5.61.1): every choice shown, which is fewer than the highest
    // minimum.
    let ordered = |min_choices: Option<&Lexical<u64>>| {
        choices(min_choices.map_or(u64::MAX, |value| *value.value()))
    };
    match part {
        BodyPart::ChoiceInteraction(interaction) => {
            choices(minimum(interaction.min_choices.as_ref()))
        }
        BodyPart::HotspotInteraction(interaction) => {
            choices(minimum(interaction.min_choices.as_ref()))
        }
        BodyPart::HottextInteraction(interaction) => {
            choices(minimum(interaction.min_choices.as_ref()))
        }
        // A required inline choice needs one choice selected (section
        // 5.74.2).
        BodyPart::InlineChoiceInteraction(interaction) => {
            let required = is_true(interaction.required.as_ref());
            choices(minimum(interaction.min_choices.as_ref()).max(u64::from(required)))
        }
        BodyPart::OrderInteraction(interaction) => ordered(interaction.min_choices.as_ref()),
        BodyPart::GraphicOrderInteraction(interaction) => ordered(interaction.min_choices.as_ref()),
        BodyPart::SelectPointInteraction(interaction) => {
            vec![Constraint::Points(minimum(
                interaction.min_choices.as_ref(),
            ))]
        }
        BodyPart::PositionObjectInteraction(interaction) => {
            vec![Constraint::Points(minimum(
                interaction.min_choices.as_ref(),
            ))]
        }
        BodyPart::ExtendedTextInteraction(interaction) => {
            vec![Constraint::Strings(minimum(
                interaction.min_strings.as_ref(),
            ))]
        }
        BodyPart::MediaInteraction(interaction) => {
            vec![Constraint::Plays(minimum(interaction.min_plays.as_ref()))]
        }
        BodyPart::AssociateInteraction(interaction) => vec![
            pairs(interaction.min_associations.as_ref()),
            uses(
                interaction
                    .choices
                    .iter()
                    .map(|choice| (&choice.choice.identifier, true, &choice.associable)),
            ),
        ],
        BodyPart::GraphicAssociateInteraction(interaction) => vec![
            pairs(interaction.min_associations.as_ref()),
            uses(
                interaction
                    .choices
                    .iter()
                    .map(|choice| (&choice.choice.identifier, true, &choice.associable)),
            ),
        ],
        BodyPart::MatchInteraction(interaction) => {
            let [first, second] = &interaction.match_sets;
            vec![
                pairs(interaction.min_associations.as_ref()),
                uses(set_choices(first, true).chain(set_choices(second, false))),
            ]
        }
        BodyPart::GapMatchInteraction(interaction) => vec![
            pairs(interaction.min_associations.as_ref()),
            uses(gap_choices(&interaction.choices)),
            Constraint::Gaps(
                interaction
                    .gaps()
                    .into_iter()
                    .filter(|gap| is_true(gap.required.as_ref()))
                    .map(|gap| gap.choice.identifier.clone())
                    .collect(),
            ),
        ],
        BodyPart::GraphicGapMatchInteraction(interaction) => vec![
            pairs(interaction.min_associations.as_ref()),
            uses(
                gap_choices(&interaction.choices).chain(
                    interaction
                        .hotspots
                        .iter()
                        .map(|hotspot| (&hotspot.choice.identifier, false, &hotspot.associable)),
                ),
            ),
        ],
        _ => Vec::new(),
    }
}

/// The minimum `value` gives; absent, it is 0.
fn minimum(value: Option<&Lexical<u64>>) -> u64 {
    value.map_or(0, |value| *value.value())
}

/// Whether an attribute is given and true.
fn is_true(attribute: Option<&Lexical<bool>>) -> bool {
    attribute.is_some_and(|value| *value.value())
}

/// The choices the interaction `part` offers.
fn offered(part: BodyPart<'_>) -> Vec<Identifier> {
    let mut choices = Vec::new();
    part.visit_content(&mut |inner| {
        if let Some(choice) = inner.choice() {
            choices.push(choice.identifier.clone());
        }
    });
    choices
}

/// The constraint that each of `choices`, each with whether it is a source
/// and its attributes as an associable choice, is in at least its
/// `match-min` pairs, where it has one.
fn uses<'c>(
    choices: impl IntoIterator<Item = (&'c Identifier, bool, &'c AssociableAttributes)>,
) -> Constraint {
    Constraint::Uses(
        choices
            .into_iter()
            .filter_map(|(choice, source, associable)| {
                let required = *associable.match_min.as_ref()?.value();
                Some(((choice.clone(), source), required))
            })
            .collect(),
    )
}

/// The choices of `set`, a set of a match interaction, each with `source`,
/// whether it is the set of the pairs' sources, and its attributes as an
/// associable choice.
fn set_choices(
    set: &SimpleMatchSet,
    source: bool,
) -> impl Iterator<Item = (&Identifier, bool, &AssociableAttributes)> {
    set.choices
        .iter()
        .map(move |choice| (&choice.choice.identifier, source, &choice.associable))
}

/// The gap texts and gap images `choices`, the sources of pairs, each with
/// its attributes as an associable choice.
fn gap_choices(
    choices: &[GapChoice],
) -> impl Iterator<Item = (&Identifier, bool, &AssociableAttributes)> {
    choices
        .iter()
        .map(|choice| (&choice.choice().identifier, true, choice.associable()))
}

#[cfg(test)]
mod tests {
    use provatia_qti::{Pair, Point};

    use super::*;
    use crate::expression::PatternError;

    /// The constraints of the one interaction of an item that declares
    /// `RESPONSE` as `declaration` and whose body is `body`.
    fn constraints_of_body(declaration: &str, body: &str) -> Vec<Constraint> {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" {declaration}/>
                 <qti-item-body>{body}</qti-item-body>
               </qti-assessment-item>"#
        ))
        .expect("the item reads");
        constraints(&item, &Patterns::new())
            .expect("the runtime compiles the constraints")
            .remove(&Identifier::from_static("RESPONSE"))
            .unwrap_or_default()
    }

    /// Every violation of `constraints` that `value` makes, in their order.
    fn checked(constraints: &[Constraint], value: &VariableValue) -> Vec<Violation> {
        constraints
            .iter()
            .flat_map(|constraint| constraint.check(value, |_| true))
            .collect()
    }

    fn identifiers(values: &[&'static str]) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|value| Single::Identifier(Identifier::from_static(value)))
                .collect(),
        )
    }

    fn pairs(values: &[(&'static str, &'static str)], directed: bool) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|(first, second)| {
                    let pair = Pair {
                        first: Identifier::from_static(first),
                        second: Identifier::from_static(second),
                    };
                    if directed {
                        Single::DirectedPair(pair)
                    } else {
                        Single::Pair(pair)
                    }
                })
                .collect(),
        )
    }

    fn strings(values: &[&str]) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|value| Single::String((*value).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn each_constraint_takes_a_response_that_meets_it_and_rejects_one_that_does_not() {
        let choices = r#"<qti-simple-choice identifier="A">Mercury</qti-simple-choice>
                         <qti-simple-choice identifier="B">Venus</qti-simple-choice>
                         <qti-simple-choice identifier="C">Earth</qti-simple-choice>"#;
        let associables = r#"<qti-simple-associable-choice identifier="A" match-max="0" match-min="1">Mars</qti-simple-associable-choice>
                             <qti-simple-associable-choice identifier="B" match-max="0">Phobos</qti-simple-associable-choice>
                             <qti-simple-associable-choice identifier="C" match-max="0">Deimos</qti-simple-associable-choice>"#;
        let points = |count: i64| {
            VariableValue::Multiple(
                (0..count)
                    .map(|x| Single::Point(Point { x, y: 0 }))
                    .collect(),
            )
        };
        let cases = [
            (
                r#"cardinality="multiple" base-type="identifier""#,
                format!(r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="0" min-choices="2">{choices}</qti-choice-interaction>"#),
                identifiers(&["A", "B"]),
                identifiers(&["A"]),
                Violation::TooFewChoices(2),
            ),
            (
                r#"cardinality="ordered" base-type="identifier""#,
                format!(r#"<qti-order-interaction response-identifier="RESPONSE">{choices}</qti-order-interaction>"#),
                identifiers(&["A", "B", "C"]),
                identifiers(&["A", "B"]),
                Violation::TooFewChoices(3),
            ),
            (
                r#"cardinality="single" base-type="identifier""#,
                r#"<p><qti-inline-choice-interaction response-identifier="RESPONSE" required="true"><qti-inline-choice identifier="A">Mars</qti-inline-choice></qti-inline-choice-interaction></p>"#.to_owned(),
                VariableValue::Single(Single::Identifier(Identifier::from_static("A"))),
                VariableValue::Null,
                Violation::TooFewChoices(1),
            ),
            (
                r#"cardinality="multiple" base-type="point""#,
                r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="0" min-choices="2"><img src="moon.png" alt="The Moon" width="10" height="10"/></qti-select-point-interaction>"#.to_owned(),
                points(2),
                points(1),
                Violation::TooFewChoices(2),
            ),
            (
                r#"cardinality="multiple" base-type="pair""#,
                format!(r#"<qti-associate-interaction response-identifier="RESPONSE" max-associations="0" min-associations="2">{associables}</qti-associate-interaction>"#),
                pairs(&[("A", "B"), ("B", "C")], false),
                pairs(&[("A", "B")], false),
                Violation::TooFewPairs(2),
            ),
            (
                r#"cardinality="multiple" base-type="pair""#,
                format!(r#"<qti-associate-interaction response-identifier="RESPONSE" max-associations="0">{associables}</qti-associate-interaction>"#),
                pairs(&[("B", "A")], false),
                pairs(&[("B", "C")], false),
                Violation::ChoiceUnderused {
                    choice: Identifier::from_static("A"),
                    required: 1,
                },
            ),
            (
                r#"cardinality="multiple" base-type="directedPair""#,
                r#"<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0">
                     <qti-gap-text identifier="Mars" match-max="0">Mars</qti-gap-text>
                     <p><qti-gap identifier="First" required="true"/> and <qti-gap identifier="Second"/></p>
                   </qti-gap-match-interaction>"#.to_owned(),
                pairs(&[("Mars", "First")], true),
                pairs(&[("Mars", "Second")], true),
                Violation::UnfilledGap(Identifier::from_static("First")),
            ),
            (
                r#"cardinality="multiple" base-type="string""#,
                r#"<qti-extended-text-interaction response-identifier="RESPONSE" min-strings="2" max-strings="3"/>"#.to_owned(),
                strings(&["Io", "Europa"]),
                strings(&["Io", ""]),
                Violation::TooFewStrings(2),
            ),
            (
                r#"cardinality="single" base-type="string""#,
                r#"<p><qti-text-entry-interaction response-identifier="RESPONSE" pattern-mask="[A-Z][a-z]+"/></p>"#.to_owned(),
                VariableValue::Single(Single::String("Phobos".to_owned())),
                VariableValue::Single(Single::String("phobos".to_owned())),
                Violation::PatternMask,
            ),
            (
                r#"cardinality="single" base-type="integer""#,
                r#"<qti-media-interaction response-identifier="RESPONSE" autostart="false" min-plays="1"><audio src="briefing.mp3"/></qti-media-interaction>"#.to_owned(),
                VariableValue::Single(Single::Integer(1)),
                VariableValue::Null,
                Violation::TooFewPlays(1),
            ),
        ];
        for (declaration, body, accepted, rejected, violation) in cases {
            let constraints = constraints_of_body(declaration, &body);
            assert_eq!(checked(&constraints, &accepted), [], "{body}");
            assert_eq!(checked(&constraints, &rejected), [violation], "{body}");
        }
    }

    #[test]
    fn a_source_and_a_target_of_directed_pairs_are_each_counted_on_their_own_side() {
        let cases = [
            (
                r#"<qti-match-interaction response-identifier="RESPONSE" max-associations="0">
                     <qti-simple-match-set>
                       <qti-simple-associable-choice identifier="Phobos" match-max="0" match-min="1">Phobos</qti-simple-associable-choice>
                       <qti-simple-associable-choice identifier="Titan" match-max="0">Titan</qti-simple-associable-choice>
                     </qti-simple-match-set>
                     <qti-simple-match-set>
                       <qti-simple-associable-choice identifier="Mars" match-max="0">Mars</qti-simple-associable-choice>
                     </qti-simple-match-set>
                   </qti-match-interaction>"#,
                ("Phobos", "Mars"),
                ("Titan", "Mars"),
                "Phobos",
            ),
            (
                r#"<qti-graphic-gap-match-interaction response-identifier="RESPONSE" max-associations="0">
                     <img src="planets.png" alt="Two planets" width="200" height="100"/>
                     <qti-gap-text identifier="Moon" match-max="0">Moon</qti-gap-text>
                     <qti-associable-hotspot identifier="Earth" shape="circle" coords="50,50,40" match-max="0" match-min="1"/>
                     <qti-associable-hotspot identifier="Mars" shape="circle" coords="150,50,40" match-max="0"/>
                   </qti-graphic-gap-match-interaction>"#,
                ("Moon", "Earth"),
                ("Moon", "Mars"),
                "Earth",
            ),
        ];
        for (body, accepted, rejected, choice) in cases {
            let constraints =
                constraints_of_body(r#"cardinality="multiple" base-type="directedPair""#, body);
            assert_eq!(checked(&constraints, &pairs(&[accepted], true)), []);
            assert_eq!(
                checked(&constraints, &pairs(&[rejected], true)),
                [Violation::ChoiceUnderused {
                    choice: Identifier::from_static(choice),
                    required: 1,
                }]
            );
        }
    }

    #[test]
    fn every_choice_used_too_little_and_every_gap_left_unfilled_is_a_violation() {
        let constraints = constraints_of_body(
            r#"cardinality="multiple" base-type="directedPair""#,
            r#"<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0" min-associations="3">
                 <qti-gap-text identifier="Mars" match-max="0" match-min="1">Mars</qti-gap-text>
                 <qti-gap-text identifier="Venus" match-max="0" match-min="1">Venus</qti-gap-text>
                 <p><qti-gap identifier="First" required="true"/> and <qti-gap identifier="Second" required="true"/></p>
               </qti-gap-match-interaction>"#,
        );
        assert_eq!(
            checked(&constraints, &VariableValue::Null),
            [
                Violation::TooFewPairs(3),
                Violation::ChoiceUnderused {
                    choice: Identifier::from_static("Mars"),
                    required: 1,
                },
                Violation::ChoiceUnderused {
                    choice: Identifier::from_static("Venus"),
                    required: 1,
                },
                Violation::UnfilledGap(Identifier::from_static("First")),
                Violation::UnfilledGap(Identifier::from_static("Second")),
            ]
        );
    }

    /// The test of interpretation INT-085 of the conformance suite.
    /// qti/item-processing#Minimum choices above the choices shown
    /// qti/item-processing#Minimum associations with a gap hidden
    #[test]
    fn a_constraint_counts_only_the_choices_the_session_shows() {
        let hidden = ["Earth", "Venus", "Second"];
        let check = |constraints: &[Constraint], value: &VariableValue| {
            constraints
                .iter()
                .flat_map(|constraint| {
                    constraint.check(value, |choice| !hidden.contains(&choice.as_str()))
                })
                .collect::<Vec<_>>()
        };
        let order = constraints_of_body(
            r#"cardinality="ordered" base-type="identifier""#,
            r#"<qti-order-interaction response-identifier="RESPONSE">
                 <qti-simple-choice identifier="Mercury">Mercury</qti-simple-choice>
                 <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
                 <qti-simple-choice identifier="Earth">Earth</qti-simple-choice>
               </qti-order-interaction>"#,
        );
        let ordered = VariableValue::Ordered(
            ["Mercury", "Mars"]
                .map(|choice| Single::Identifier(Identifier::from_static(choice)))
                .to_vec(),
        );
        assert_eq!(check(&order, &ordered), []);
        assert_eq!(checked(&order, &ordered), [Violation::TooFewChoices(3)]);
        let choice = constraints_of_body(
            r#"cardinality="multiple" base-type="identifier""#,
            r#"<qti-choice-interaction response-identifier="RESPONSE" min-choices="3" max-choices="3">
                 <qti-simple-choice identifier="Mercury">Mercury</qti-simple-choice>
                 <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
                 <qti-simple-choice identifier="Earth">Earth</qti-simple-choice>
               </qti-choice-interaction>"#,
        );
        let chosen = VariableValue::Multiple(
            ["Mercury", "Mars"]
                .map(|choice| Single::Identifier(Identifier::from_static(choice)))
                .to_vec(),
        );
        assert_eq!(check(&choice, &chosen), [], "Earth is hidden");
        assert_eq!(checked(&choice, &chosen), [Violation::TooFewChoices(3)]);
        let gaps = constraints_of_body(
            r#"cardinality="multiple" base-type="directedPair""#,
            r#"<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0">
                 <qti-gap-text identifier="Mars" match-max="0" match-min="1">Mars</qti-gap-text>
                 <qti-gap-text identifier="Venus" match-max="0" match-min="1">Venus</qti-gap-text>
                 <p><qti-gap identifier="First" required="true"/> and <qti-gap identifier="Second" required="true"/></p>
               </qti-gap-match-interaction>"#,
        );
        let filled = pairs(&[("Mars", "First")], true);
        assert_eq!(check(&gaps, &filled), []);
        let associated = constraints_of_body(
            r#"cardinality="multiple" base-type="directedPair""#,
            r#"<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0" min-associations="2">
                 <qti-gap-text identifier="Mars" match-max="0">Mars</qti-gap-text>
                 <p><qti-gap identifier="First"/> and <qti-gap identifier="Second"/></p>
               </qti-gap-match-interaction>"#,
        );
        assert_eq!(check(&associated, &filled), [], "Second is hidden");
        assert_eq!(checked(&associated, &filled), [Violation::TooFewPairs(2)]);
        assert_eq!(
            checked(&gaps, &filled),
            [
                Violation::ChoiceUnderused {
                    choice: Identifier::from_static("Venus"),
                    required: 1,
                },
                Violation::UnfilledGap(Identifier::from_static("Second")),
            ]
        );
    }

    #[test]
    fn min_strings_counts_the_numbers_of_an_extended_text_interaction_bound_to_numbers() {
        let constraints = constraints_of_body(
            r#"cardinality="multiple" base-type="integer""#,
            r#"<qti-extended-text-interaction response-identifier="RESPONSE" min-strings="2" max-strings="3"/>"#,
        );
        let moons = VariableValue::Multiple(vec![Single::Integer(2), Single::Integer(16)]);
        assert_eq!(checked(&constraints, &moons), []);
        assert_eq!(
            checked(
                &constraints,
                &VariableValue::Multiple(vec![Single::Integer(2)])
            ),
            [Violation::TooFewStrings(2)]
        );
    }

    #[test]
    fn min_strings_counts_a_record_as_the_one_string_typed() {
        let constraints = constraints_of_body(
            r#"cardinality="record""#,
            r#"<qti-extended-text-interaction response-identifier="RESPONSE" min-strings="2"/>"#,
        );
        let typed = VariableValue::Record(vec![
            (
                Identifier::from_static("stringValue"),
                Single::String("2".to_owned()),
            ),
            (Identifier::from_static("integerValue"), Single::Integer(2)),
        ]);
        assert_eq!(checked(&constraints, &typed), [Violation::TooFewStrings(2)]);
    }

    /// The test of interpretation INT-042 of the conformance suite.
    #[test]
    fn a_pattern_mask_matches_the_strings_typed_and_not_an_absent_response() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="DISTANCE" cardinality="single" base-type="float"/>
                 <qti-response-declaration identifier="TYPED" cardinality="single" base-type="string"/>
                 <qti-response-declaration identifier="MOON" cardinality="single" base-type="float"/>
                 <qti-item-body><p>
                   <qti-text-entry-interaction response-identifier="DISTANCE" string-identifier="TYPED" pattern-mask="[0-9]+\.[0-9]{2}"/>
                   <qti-text-entry-interaction response-identifier="MOON" pattern-mask="[0-9]+\.[0-9]{2}"/>
                 </p></qti-item-body>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        let mut constraints =
            constraints(&item, &Patterns::new()).expect("the runtime compiles the masks");
        assert!(
            !constraints.contains_key(&Identifier::from_static("DISTANCE")),
            "the mask of an interaction with string-identifier constrains the string typed"
        );
        let typed = constraints
            .remove(&Identifier::from_static("TYPED"))
            .expect("the string typed is constrained");
        let string = |text: &str| VariableValue::Single(Single::String(text.to_owned()));
        assert_eq!(checked(&typed, &string("2.50")), []);
        assert_eq!(checked(&typed, &string("2.5")), [Violation::PatternMask]);
        assert_eq!(checked(&typed, &string("")), [], "no response");
        assert_eq!(checked(&typed, &VariableValue::Null), [], "no response");
        let moon = constraints
            .remove(&Identifier::from_static("MOON"))
            .expect("a number without its string is constrained by the mask");
        assert_eq!(
            checked(&moon, &VariableValue::Single(Single::Float(2.5))),
            [],
            "a number holds no string to match"
        );
    }

    #[test]
    fn a_pattern_mask_the_runtime_does_not_compile_is_not_run() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE" pattern-mask="a{1001}"/></p></qti-item-body>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        assert_eq!(
            constraints(&item, &Patterns::new()),
            Err(ItemSupportError::Pattern {
                pattern: "a{1001}".to_owned(),
                error: PatternError::Positions,
            })
        );
    }
}
