//! The keys that no candidate can give: the correct response, or the mapping,
//! of a response variable that holds a value which its interaction does not
//! offer, or a correct response of more values than an answer holds. QTI does
//! not forbid them, and an author learns of them here.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::answer_scores::{AnswerScores, MAXSCORE, SCORE, bounded};
use crate::content::BodyPart;
use crate::content::interaction::{Pairs, unlimited};
use crate::diagnostics::Location;
use crate::item::AssessmentItem;
use crate::processing::StandardTemplate;
use crate::simple_types::Identifier;
use crate::variable_value::shown;
use crate::variables::ResponseDeclaration;

/// A response variable whose key no candidate can give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedKey {
    /// The response variable.
    pub variable: Identifier,
    /// The values of the key that no candidate can give, a pair as its two
    /// ends with a space between them.
    pub values: BTreeSet<String>,
    /// How many values of the correct response an answer holds at most,
    /// where they are more.
    pub most: Option<u64>,
    /// The options of the interaction, in document order.
    pub options: Vec<Identifier>,
    /// Where the declaration of the variable was read from.
    pub location: Location,
}

impl AssessmentItem {
    /// The response variables, in document order, whose correct response, or
    /// whose mapping where it gives points, holds a value that no candidate
    /// can give: one that names no option of the interaction, or a pair that
    /// it does not let a candidate make. With them that whose correct response
    /// holds more values than an answer, or an option more often than an
    /// answer uses it. A correct response that template processing sets, and
    /// the key of an interaction that lists no options, are not among them.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(
    ///     r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons of Mars" time-dependent="false">
    ///   <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    ///     <qti-correct-response><qti-value>C</qti-value></qti-correct-response>
    ///   </qti-response-declaration>
    ///   <qti-item-body>
    ///     <qti-choice-interaction response-identifier="RESPONSE">
    ///       <qti-simple-choice identifier="A">Phobos</qti-simple-choice>
    ///       <qti-simple-choice identifier="B">Deimos</qti-simple-choice>
    ///     </qti-choice-interaction>
    ///   </qti-item-body>
    /// </qti-assessment-item>"#,
    /// )?;
    /// let [key] = &item.unmatched_keys()[..] else { panic!("one variable") };
    /// assert_eq!(key.variable.as_str(), "RESPONSE");
    /// assert!(key.values.iter().eq(["C"]));
    /// assert_eq!(key.options.len(), 2);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn unmatched_keys(&self) -> Vec<UnmatchedKey> {
        let offers = Offer::of_each(self);
        let corrected = self.corrected_by_template();
        self.response_declarations
            .iter()
            .filter_map(|declaration| {
                let offer = offers.get(&declaration.identifier)?;
                let correct: Vec<_> = declared_correct(declaration, &corrected).collect();
                let most = offer.exceeded_by(&correct);
                let values: BTreeSet<_> = correct
                    .into_iter()
                    .chain(worth_points(declaration))
                    .filter(|value| !offer.holds(value))
                    .map(|value| ends(value).collect::<Vec<_>>().join(" "))
                    .collect();
                (!values.is_empty() || most.is_some()).then(|| UnmatchedKey {
                    variable: declaration.identifier.clone(),
                    values,
                    most,
                    options: offer.options.iter().copied().cloned().collect(),
                    location: declaration.location,
                })
            })
            .collect()
    }

    /// The options and pairs that a correct response of the item names, or an
    /// entry of a mapping that gives points, and that a candidate who was given
    /// `given`, another version of it, cannot choose, unless the scoring of
    /// that one names them too. What only a rule of response processing names
    /// is not found.
    #[must_use]
    pub fn options_missing_in(&self, given: &AssessmentItem) -> BTreeSet<String> {
        let scored = AssessmentItem {
            response_declarations: self.response_declarations.clone(),
            template_processing: self.template_processing.clone(),
            ..given.clone()
        };
        let unmatched = |item: &AssessmentItem| {
            let keys = item.unmatched_keys().into_iter();
            let named = keys.flat_map(|key| {
                let UnmatchedKey {
                    variable, values, ..
                } = key;
                values
                    .into_iter()
                    .map(move |value| (variable.clone(), value))
            });
            named.collect::<BTreeSet<_>>()
        };
        let missing = &unmatched(&scored) - &unmatched(given);
        missing.into_iter().map(|(_, value)| value).collect()
    }

    /// Whether the item can be seen to give every response no points: a
    /// standard response processing template scores it, and compares its
    /// response with one that no candidate can give, or gives the right one
    /// nothing, and a wrong one no more; or maps it, and nothing that a
    /// candidate can give is worth more than 0. Nobody can give a text that
    /// shows nothing.
    #[must_use]
    pub fn scores_nobody(&self) -> bool {
        let Some((template, declaration)) = self.scored_by_template() else {
            return false;
        };
        let offers = Offer::of_each(self);
        let offer = offers.get(&declaration.identifier);
        let is_out_of_reach = || {
            let corrected = self.corrected_by_template();
            let correct: Vec<_> = declared_correct(declaration, &corrected).collect();
            !correct.iter().all(|value| can_be_given(offer, value))
                || offer.is_some_and(|offer| offer.exceeded_by(&correct).is_some())
        };
        let gives_nothing = |outcome| {
            let number = self.number_at_start(outcome);
            number.is_some_and(|number| number <= 0.0)
        };
        match template {
            StandardTemplate::MatchCorrect => is_out_of_reach(),
            // A wrong answer keeps what SCORE starts with.
            StandardTemplate::MatchBasic => {
                gives_nothing(SCORE) && (gives_nothing(MAXSCORE) || is_out_of_reach())
            }
            StandardTemplate::MapResponse | StandardTemplate::MapResponseFeedback => {
                AnswerScores::mapped(declaration, offer)
                    .is_some_and(|scores| bounded(declaration, scores.maximum) <= 0.0)
            }
            StandardTemplate::MapResponsePoint => false,
        }
    }

    /// The standard response processing template that scores the item, with
    /// the response variable it reads.
    fn scored_by_template(&self) -> Option<(StandardTemplate, &ResponseDeclaration)> {
        let template = self.response_processing.as_ref()?.standard_template()?;
        let response = self.response_declaration(&Identifier::from_static("RESPONSE"))?;
        Some((template, response))
    }
}

/// What an interaction lists for a candidate to choose from.
pub(super) struct Offer<'i> {
    options: Vec<&'i Identifier>,
    names: HashSet<&'i str>,
    /// The pairs it lets a candidate make, where an answer holds pairs.
    pairs: Option<Pairs<'i>>,
    /// How many values an answer holds at most.
    pub(super) most: u64,
}

impl<'i> Offer<'i> {
    /// The offer of each interaction of `item` that lists its options, by the
    /// response variable it is bound to.
    pub(super) fn of_each(item: &'i AssessmentItem) -> HashMap<&'i Identifier, Self> {
        let mut offers: HashMap<_, Self> = HashMap::new();
        let Some(body) = &item.item_body else {
            return offers;
        };
        body.visit(|part| {
            let Some(response) = part.response_identifier() else {
                return;
            };
            let mut options = Vec::new();
            part.visit_content(&mut |inner| {
                options.extend(inner.choice().map(|choice| &choice.identifier));
            });
            if options.is_empty() {
                return;
            }
            offers.insert(
                response,
                Self {
                    names: options.iter().map(|option| option.as_str()).collect(),
                    options,
                    pairs: Pairs::of(part),
                    most: unlimited(most_values(part)),
                },
            );
        });
        offers
    }

    /// Whether a candidate can give `value`, an identifier or a pair.
    pub(super) fn holds(&self, value: &str) -> bool {
        match &self.pairs {
            Some(pairs) => pair(value).is_some_and(|pair| pairs.made_of(pair).is_some()),
            None => ends(value).all(|end| self.names.contains(end)),
        }
    }

    /// Whether an answer may hold more than one option. Of pairs, it does not
    /// say, since not every two go together.
    pub(super) fn takes_several_options(&self) -> bool {
        self.pairs.is_none() && self.most > 1
    }

    /// Whether each value that a candidate can give is one of `values`. Pairs
    /// are not gone through.
    pub(super) fn is_within(&self, values: &HashSet<&str>) -> bool {
        self.pairs.is_none() && self.names.is_subset(values)
    }

    /// How many of `key`, the values of a correct response, an answer holds
    /// at most, when they are more.
    fn exceeded_by(&self, key: &[&str]) -> Option<u64> {
        let count = |values: usize| u64::try_from(values).unwrap_or(u64::MAX);
        let most = match &self.pairs {
            // One that no candidate can make is reported by itself.
            Some(_) if !key.iter().all(|value| self.holds(value)) => u64::MAX,
            Some(pairs) => pairs.most_of(key.iter().copied().filter_map(pair)),
            None => count(
                key.iter()
                    .flat_map(|value| ends(value))
                    .collect::<HashSet<_>>()
                    .len(),
            ),
        };
        let most = most.min(self.most);
        (count(key.len()) > most).then_some(most)
    }
}

/// Whether a candidate can give `value` to the interaction that has `offer`,
/// or to one that lists no options, where a text that shows nothing is no
/// answer.
pub(super) fn can_be_given(offer: Option<&Offer<'_>>, value: &str) -> bool {
    offer.map_or_else(
        || !shown(value).trim().is_empty(),
        |offer| offer.holds(value),
    )
}

/// How many options or pairs the interaction `part` takes; 0 sets no limit.
fn most_values(part: BodyPart<'_>) -> u64 {
    match part {
        BodyPart::ChoiceInteraction(interaction) => interaction.max_choices(),
        BodyPart::GraphicOrderInteraction(interaction) => interaction.max_choices(),
        BodyPart::HotspotInteraction(interaction) => interaction.max_choices(),
        BodyPart::HottextInteraction(interaction) => interaction.max_choices(),
        BodyPart::OrderInteraction(interaction) => interaction.max_choices(),
        BodyPart::AssociateInteraction(interaction) => interaction.max_associations(),
        BodyPart::GapMatchInteraction(interaction) => interaction.max_associations(),
        BodyPart::GraphicAssociateInteraction(interaction) => interaction.max_associations(),
        BodyPart::GraphicGapMatchInteraction(interaction) => interaction.max_associations(),
        BodyPart::MatchInteraction(interaction) => interaction.max_associations(),
        _ => 0,
    }
}

/// The identifiers that `value` holds: one, or the two ends of a pair.
fn ends(value: &str) -> impl Iterator<Item = &str> {
    value.split_ascii_whitespace()
}

fn pair(value: &str) -> Option<[&str; 2]> {
    ends(value).collect::<Vec<_>>().try_into().ok()
}

/// The values of the correct response of `declaration`, or none when
/// template processing sets another: `corrected` are the variables whose
/// correct response it sets.
fn declared_correct<'i>(
    declaration: &'i ResponseDeclaration,
    corrected: &HashSet<&Identifier>,
) -> impl Iterator<Item = &'i str> + use<'i> {
    let declared = declaration.correct_response.as_ref();
    declared
        .filter(|_| !corrected.contains(&declaration.identifier))
        .into_iter()
        .flat_map(|correct| &correct.values)
        .map(|value| value.value.text())
}

/// The values that the mapping of `declaration` gives points for.
fn worth_points(declaration: &ResponseDeclaration) -> impl Iterator<Item = &str> {
    declaration
        .mapping
        .iter()
        .flat_map(|mapping| &mapping.entries)
        .filter(|entry| *entry.mapped_value.value() > 0.0)
        .map(|entry| entry.map_key.as_str())
}
